//! Candidatures : un ticket ouvert par quelqu'un hors du clan porte les boutons
//! « Accepter la candidature » et « Refuser ». Accepter (`ticket.candidature`,
//! Leads par défaut) pose le rôle membre (Soldat) et lance l'accueil Steam ;
//! refuser note la décision. Les deux sont journalisés.
//!
//! Les boutons n'apparaissent que si le serveur des tickets est aussi un
//! serveur du clan, et que la personne y est présente sans en faire partie :
//! c'est sur ce serveur que le rôle est posé.

use crate::{
    discord::{
        components::{self, ButtonExt as _},
        interaction::{Ix, Reply},
    },
    modmail::{Modmail, models::Thread},
    modules::{
        audit::{self, Action, Entry},
        permissions::{self, Perm, Roles},
        steam,
    },
    util::ids::encode_custom_id,
};
use anyhow::Result;
use twilight_http::request::AuditLogReason as _;
use twilight_model::{
    channel::message::{Component, component::ButtonStyle},
    id::{
        Id,
        marker::{GuildMarker, RoleMarker, UserMarker},
    },
};

/// Place d'une personne sur le serveur du clan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Pas sur le serveur : aucun rôle à poser.
    Absent,
    /// Déjà membre du clan (Soldat, Lieutenant ou Lead).
    Member,
    /// Présente sans rang : une candidature est possible.
    Candidate,
}

/// Place d'une personne d'après ses rôles (`None` : absente du serveur).
pub fn standing(roles: &Roles, held: Option<&[String]>) -> Standing {
    match held {
        None => Standing::Absent,
        Some(held) if roles.in_group(held) => Standing::Member,
        Some(_) => Standing::Candidate,
    }
}

/// Rangée « Accepter la candidature » / « Refuser » sous l'en-tête du ticket.
pub fn row(namespace: &str, thread_id: &str) -> Component {
    let id = |action: &str| encode_custom_id(namespace, action, thread_id, None);
    components::row(vec![
        Component::Button(
            components::button(id("cand-accept"), "Accepter la candidature", ButtonStyle::Success).with_emoji("✅"),
        ),
        Component::Button(components::button(id("cand-refuse"), "Refuser", ButtonStyle::Danger).with_emoji("❌")),
    ])
}

/// La rangée de candidature fait-elle partie de ces composants ?
pub fn has_row(rows: &[Component]) -> bool {
    rows.iter().any(|row| match row {
        Component::ActionRow(row) => row.components.iter().any(|c| match c {
            Component::Button(button) => button.custom_id.as_deref().is_some_and(|id| id.contains(":cand-")),
            _ => false,
        }),
        _ => false,
    })
}

/// Le ticket doit-il proposer la candidature ? Serveur des tickets du clan, et
/// personne présente sans rang.
pub async fn offered(ctx: &crate::context::Ctx, modmail: &Modmail, user_id: Id<UserMarker>) -> Result<bool> {
    let guild_id = modmail.config.inbox_server_id;
    if !modmail.config.is_main_server(guild_id) {
        return Ok(false);
    }
    let roles = permissions::service::roles(&ctx.db, &guild_id.to_string()).await?;
    let held: Option<Vec<String>> =
        ctx.cache.member(guild_id, user_id).map(|m| m.roles().iter().map(ToString::to_string).collect());
    Ok(standing(&roles, held.as_deref()) == Standing::Candidate)
}

/// Bouton « Accepter la candidature » ou « Refuser ».
pub async fn decide(ix: &Ix, modmail: &Modmail, thread: &Thread, accept: bool) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return Ok(());
    };
    if !permissions::require(ix, Perm::TicketCandidature).await? {
        return Ok(());
    }
    let Ok(user_id) = thread.user_id.parse::<Id<UserMarker>>() else {
        return ix.notify("Identifiant du candidat illisible.").await;
    };
    if accept {
        let Some(role) = member_role(ix, guild_id).await? else {
            return Ok(());
        };
        let roles = permissions::service::roles(&ix.ctx.db, &guild_id.to_string()).await?;
        let held: Option<Vec<String>> =
            ix.ctx.cache.member(guild_id, user_id).map(|m| m.roles().iter().map(ToString::to_string).collect());
        match standing(&roles, held.as_deref()) {
            Standing::Absent => {
                return ix
                    .notify(format!(
                        "{} n'est plus sur le serveur : invite-le d'abord, puis accepte sa candidature.",
                        thread.user_name
                    ))
                    .await;
            }
            Standing::Member => {
                remove_row(ix).await;
                return ix.notify(format!("{} fait déjà partie du clan.", thread.user_name)).await;
            }
            Standing::Candidate => {}
        }
        ix.defer_update().await?;
        let added = ix.ctx.http.add_guild_member_role(guild_id, user_id, role).reason("Candidature acceptée").await;
        if let Err(error) = added {
            tracing::warn!(?error, %guild_id, %user_id, "candidature : rôle membre impossible à poser");
            return ix
                .notify(
                    "Impossible de poser le rôle membre : vérifie que le bot a « Gérer les rôles » et que son rôle est \
                     placé au-dessus du rôle membre.",
                )
                .await;
        }
        audit::record(ix, Entry::new(Action::CandidatureAccept, Some(thread.user_id.clone()), String::new())).await;
        let welcome = steam::welcome::start(&ix.ctx, guild_id, user_id).await.unwrap_or_else(|error| {
            tracing::warn!(?error, %guild_id, %user_id, "candidature : accueil Steam impossible");
            Some(false)
        });
        remove_row(ix).await;
        let text = accepted_text(&ix.username(), &role.to_string(), welcome);
        modmail.post_system_message(&ix.ctx, thread, &text).await?;
    } else {
        ix.defer_update().await?;
        audit::record(ix, Entry::new(Action::CandidatureRefuse, Some(thread.user_id.clone()), String::new())).await;
        remove_row(ix).await;
        let text = format!(
            "❌ Candidature refusée par **{}**. Réponds au candidat avant de fermer le ticket si besoin.",
            ix.username()
        );
        modmail.post_system_message(&ix.ctx, thread, &text).await?;
    }
    Ok(())
}

/// Rôle membre du serveur, ou réponse qui dit comment le régler.
async fn member_role(ix: &Ix, guild_id: Id<GuildMarker>) -> Result<Option<Id<RoleMarker>>> {
    let roles = permissions::service::roles(&ix.ctx.db, &guild_id.to_string()).await?;
    match roles.member.as_deref().and_then(|role| role.parse().ok()) {
        Some(role) => Ok(Some(role)),
        None => {
            ix.reply(Reply::ephemeral(
                "Le rôle membre du clan n'est pas configuré : un admin doit le régler avec \
                 `/config permission role_membre:@…`.",
            ))
            .await?;
            Ok(None)
        }
    }
}

/// Retire la rangée de candidature du message d'en-tête (la décision est prise).
async fn remove_row(ix: &Ix) {
    let Some(message) = &ix.interaction.message else { return };
    let kept: Vec<Component> =
        message.components.iter().filter(|row| !has_row(std::slice::from_ref(row))).cloned().collect();
    if let Err(error) = ix.ctx.http.update_message(message.channel_id, message.id).components(Some(&kept)).await {
        tracing::warn!(?error, "candidature : en-tête du ticket impossible à mettre à jour");
    }
}

/// Message du ticket après acceptation ; `welcome` : résultat de l'accueil Steam (`None` : rien à
/// envoyer, compte déjà lié ou accueil coupé).
fn accepted_text(by: &str, role: &str, welcome: Option<bool>) -> String {
    let steam = match welcome {
        Some(true) => ", accueil Steam envoyé en message privé",
        Some(false) => {
            ", accueil Steam non remis (messages privés fermés ?) : la liaison Steam se fait aussi depuis le site"
        }
        None => "",
    };
    format!("✅ Candidature acceptée par **{by}** : rôle <@&{role}> posé{steam}.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ticket_says_whether_the_steam_welcome_left() {
        assert_eq!(
            accepted_text("Kestrel", "100", Some(true)),
            "✅ Candidature acceptée par **Kestrel** : rôle <@&100> posé, accueil Steam envoyé en message privé."
        );
        assert!(accepted_text("Kestrel", "100", Some(false)).contains("non remis"));
        assert_eq!(
            accepted_text("Kestrel", "100", None),
            "✅ Candidature acceptée par **Kestrel** : rôle <@&100> posé."
        );
    }

    fn roles() -> Roles {
        Roles { member: Some("100".into()), grade: Some("200".into()), lead: Some("300".into()) }
    }

    #[test]
    fn only_someone_on_the_server_without_rank_is_a_candidate() {
        let held = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
        assert_eq!(standing(&roles(), None), Standing::Absent);
        assert_eq!(standing(&roles(), Some(&held(&[]))), Standing::Candidate);
        assert_eq!(standing(&roles(), Some(&held(&["999"]))), Standing::Candidate);
        assert_eq!(standing(&roles(), Some(&held(&["100"]))), Standing::Member);
        assert_eq!(standing(&roles(), Some(&held(&["300"]))), Standing::Member, "un Lead aussi");
        // Rôle membre pas encore réglé : personne n'est du clan, tout présent est candidat.
        assert_eq!(standing(&Roles::default(), Some(&held(&["100"]))), Standing::Candidate);
    }

    #[test]
    fn the_candidature_row_is_recognised_among_the_ticket_controls() {
        let controls = crate::modmail::buttons::controls("t1", None);
        assert!(!has_row(&controls));
        let mut with = controls.clone();
        with.push(row(crate::modmail::buttons::NAMESPACE, "t1"));
        assert!(has_row(&with));
        let Component::ActionRow(buttons) = &with[1] else { panic!("rangée attendue") };
        assert_eq!(buttons.components.len(), 2);
    }
}
