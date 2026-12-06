//! État des panneaux d'information pour `/config etat` et le site : salon de
//! chaque panneau, rôle d'acceptation du règlement (et sa sûreté), module ticket.

use super::{Kind, RoleFacts, accept_role_refusal, service::Panel};
use crate::{
    context::Ctx,
    discord::rights::Problem,
    modules::{
        permissions, sanctions,
        status::{ModuleStatus, module, optional, optional_ref, required},
        status_lot1::Probe,
    },
};
use anyhow::Result;
use twilight_model::id::{
    Id,
    marker::{GuildMarker, RoleMarker},
};

const ROLE_FIX: &str = "/config infos role_acceptation:@…";

/// Refus du rôle d'acceptation `role` d'après la base (rangs, Modo) et le cache
/// du bot (intégration, permissions) : au réglage, au clic et dans `/config etat`.
pub async fn role_refusal(ctx: &Ctx, guild_id: Id<GuildMarker>, role: &str) -> Result<Option<String>> {
    let guild = guild_id.to_string();
    let ranks = permissions::service::roles(&ctx.db, &guild).await?;
    let modo = sanctions::service::modo_role(&ctx.db, &guild).await?;
    let facts = role
        .parse::<Id<RoleMarker>>()
        .ok()
        .and_then(|id| ctx.cache.role(id))
        .map(|cached| RoleFacts { managed: cached.resource().managed, permissions: cached.resource().permissions });
    Ok(accept_role_refusal(role, &guild, &ranks, modo.as_deref(), facts))
}

/// Commande qui règle le salon d'un panneau.
pub fn channel_fix(kind: Kind) -> String {
    format!("/config infos {}:#…", kind.code())
}

/// Détail court d'un panneau bloqué, pour `/config etat`.
pub fn problem_detail(problem: &Problem) -> String {
    let state = if problem.update { "Panneau pas à jour" } else { "Panneau non publié" };
    format!("{state} : {}", problem.short())
}

/// `role_refusal` : refus de [`accept_role_refusal`] pour le rôle réglé.
/// `tickets` : le module ticket est configuré (un message privé au bot ouvre un ticket).
/// `publish` : ce qui empêche le bot de publier un panneau dans son salon
/// ([`publish::problem`](super::publish::problem)).
pub fn status(
    panels: &[Panel],
    accept_role: Option<&str>,
    channel: Probe,
    role: Probe,
    role_refusal: Option<&str>,
    tickets: bool,
    publish: &dyn Fn(&Panel) -> Option<Problem>,
) -> ModuleStatus {
    let used = panels.iter().any(|p| p.channel_id.is_some());
    let mut checks: Vec<_> = panels
        .iter()
        .map(|panel| {
            let label = format!("Salon du panneau « {} »", panel.kind.label());
            match (channel(panel.channel_id.as_deref()), publish(panel)) {
                // Salon présent, mais le bot ne peut pas y écrire : le droit se donne dans le salon, rien à taper.
                (Some(Ok(())), Some(problem)) => required(&label, false, Some(problem_detail(&problem)), ""),
                (state, _) => optional_ref(&label, state, "Panneau non publié.", &channel_fix(panel.kind)),
            }
        })
        .collect();
    let label = "Rôle d'acceptation du règlement";
    checks.push(match (role(accept_role), role_refusal) {
        // Rôle présent mais devenu dangereux : « J'accepte » ne le pose plus.
        (Some(Ok(())), Some(refusal)) => required(label, false, Some(refusal.to_owned()), ROLE_FIX),
        (state, _) => optional_ref(label, state, "« J'accepte » ne pose aucun rôle.", ROLE_FIX),
    });
    let asks_dm = panels.iter().any(|p| p.kind != Kind::Reglement && p.channel_id.is_some());
    if asks_dm {
        checks.push(optional(
            "Module ticket",
            tickets,
            "Non configuré : les panneaux invitent à écrire au bot, mais aucun ticket ne s'ouvre.",
            "config.ini du module ticket",
        ));
    }
    module("infos", "Panneaux d'information", used, checks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        discord::rights::{Blocked, Channel},
        modules::status::Status,
    };

    fn probe(id: Option<&str>) -> Option<Result<(), String>> {
        id.map(|id| if id == "9" { Err(format!("{id} introuvable")) } else { Ok(()) })
    }

    fn fine(_: &Panel) -> Option<Problem> {
        None
    }

    fn panels(channels: [Option<&str>; 3]) -> Vec<Panel> {
        Kind::ALL
            .into_iter()
            .zip(channels)
            .map(|(kind, channel)| Panel {
                kind,
                channel_id: channel.map(str::to_owned),
                message_id: None,
                title: None,
                body: None,
                image_url: None,
                footer: None,
                open: true,
                updated_by: None,
                updated_at: None,
            })
            .collect()
    }

    #[test]
    fn the_panels_are_optional_and_say_how_to_publish_them() {
        let fresh = status(&panels([None, None, None]), None, &probe, &probe, None, true, &fine);
        assert_eq!(fresh.status, Status::Off);
        assert_eq!(fresh.checks[0].fix.as_deref(), Some("/config infos reglement:#…"));
        assert_eq!(fresh.checks[3].fix.as_deref(), Some("/config infos role_acceptation:@…"));
        let rules = status(&panels([Some("1"), None, None]), None, &probe, &probe, None, false, &fine);
        assert_eq!(rules.status, Status::Ok, "le règlement seul ne demande pas le module ticket");
        let deleted = status(&panels([Some("9"), None, None]), None, &probe, &probe, None, true, &fine);
        assert_eq!(deleted.status, Status::Incomplete, "salon réglé puis supprimé");
    }

    #[test]
    fn help_without_the_ticket_module_is_flagged() {
        let help = status(&panels([None, Some("2"), None]), None, &probe, &probe, None, false, &fine);
        let ticket = help.checks.iter().find(|c| c.label == "Module ticket").expect("contrôle du module ticket");
        assert!(ticket.detail.as_deref().unwrap_or_default().contains("aucun ticket"));
        let ready = status(&panels([None, Some("2"), None]), None, &probe, &probe, None, true, &fine);
        assert!(ready.checks.iter().all(|c| c.detail.as_deref() != ticket.detail.as_deref()));
    }

    #[test]
    fn an_unsafe_acceptance_role_fails_the_module() {
        let unsafe_role =
            status(&panels([Some("1"), None, None]), Some("5"), &probe, &probe, Some("trop puissant"), true, &fine);
        assert_eq!(unsafe_role.status, Status::Incomplete);
        let check =
            unsafe_role.checks.iter().find(|c| c.label.starts_with("Rôle d'acceptation")).expect("contrôle du rôle");
        assert_eq!(check.detail.as_deref(), Some("trop puissant"));
        assert_eq!(check.fix.as_deref(), Some("/config infos role_acceptation:@…"));
        let safe = status(&panels([Some("1"), None, None]), Some("5"), &probe, &probe, None, true, &fine);
        assert_eq!(safe.status, Status::Ok);
    }

    #[test]
    fn a_panel_the_bot_cannot_post_in_fails_the_module() {
        // Bug du 6 décembre 2026 : salon réglé et présent, mais le bot n'a pas le droit d'y écrire.
        let blocked = |panel: &Panel| {
            (panel.kind == Kind::Reglement).then(|| Problem {
                what: panel.kind.what(),
                channel: Channel { id: "1".into(), name: Some("règlement".into()) },
                update: panel.message_id.is_some(),
                blocked: Blocked::Missing(vec!["Envoyer des messages"]),
            })
        };
        let state = status(&panels([Some("1"), None, None]), None, &probe, &probe, None, true, &blocked);
        assert_eq!(state.status, Status::Incomplete);
        let check = &state.checks[0];
        assert!(!check.ok);
        assert_eq!(
            check.detail.as_deref(),
            Some("Panneau non publié : il me manque « Envoyer des messages » dans #règlement")
        );
        assert_eq!(check.fix.as_deref().unwrap_or_default(), "", "rien à taper : le droit se donne dans le salon");
        // Déjà publié : le panneau reste en place, mais n'est plus à jour.
        let mut published = panels([Some("1"), None, None]);
        published[0].message_id = Some("7".into());
        let stale = status(&published, None, &probe, &probe, None, true, &blocked);
        assert!(stale.checks[0].detail.as_deref().is_some_and(|d| d.starts_with("Panneau pas à jour : il me manque")));
        // Salon introuvable : ce constat-là prime.
        let deleted = status(&panels([Some("9"), None, None]), None, &probe, &probe, None, true, &blocked);
        assert_eq!(deleted.checks[0].detail.as_deref(), Some("9 introuvable"));
        // Panneau sans salon : rien à vérifier.
        let unset = status(&panels([None, None, None]), None, &probe, &probe, None, true, &blocked);
        assert!(unset.checks[0].ok);
    }
}
