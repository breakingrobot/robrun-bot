//! Boutons, menus et formulaires des minuteurs : lancer depuis le tableau du
//! clan, mes minuteurs (arrêter, relancer), mes améliorations, et « Relancer »
//! du message privé d'échéance.

use super::{
    Kind, TOOLS_MAX, Upgrades, actions, commands, duration, service,
    views::{self, cid},
};
use crate::{
    discord::{
        commands::modal_select,
        components::{label, select_option, string_select},
        interaction::{Ix, Reply},
        messages::parse_id,
    },
    modules::permissions::{Grants, Holder, Perm},
    util::ids::CustomId,
};
use anyhow::Result;
use twilight_model::{
    application::interaction::{message_component::MessageComponentInteractionData, modal::ModalInteractionData},
    channel::message::Component,
    id::marker::GuildMarker,
};

pub async fn component(ix: &Ix, custom_id: &CustomId<'_>, data: &MessageComponentInteractionData) -> Result<()> {
    let picked = data.values.first().map(String::as_str);
    match custom_id.action {
        // Message privé : le serveur voyage dans l'identifiant du bouton.
        "relaunch" => relaunch_from_dm(ix, custom_id.id, custom_id.payload.unwrap_or_default()).await,
        "start" => choose_kind(ix).await,
        "start-kind" => match picked.and_then(Kind::from_code) {
            Some(kind) => commands::start(ix, kind, None, None).await,
            None => Ok(()),
        },
        "mine" => commands::list(ix).await,
        "stop" => match picked {
            Some(id) => commands::stop(ix, id).await,
            None => Ok(()),
        },
        "relaunch-menu" => match picked {
            Some(id) => commands::relaunch(ix, id).await,
            None => Ok(()),
        },
        "upgrades" => upgrades_modal(ix).await,
        _ => Ok(()),
    }
}

/// Choix du type, avec la durée calculée pour la personne.
async fn choose_kind(ix: &Ix) -> Result<()> {
    let Some(guild) = commands::guild_of(ix).await? else { return Ok(()) };
    if !commands::may_act(ix).await? {
        return Ok(());
    }
    let upgrades = service::upgrades(&ix.ctx.db, &guild, &ix.user_id().to_string()).await?;
    let durations = service::durations(&ix.ctx.db, &guild).await?;
    let choices: Vec<_> = Kind::ALL.iter().map(|k| (*k, duration(*k, &upgrades, &durations))).collect();
    ix.reply(
        Reply::ephemeral("Quel minuteur lancer ? Nom ou durée à la main : `/minuteur lancer`.")
            .with_components(views::kind_menu(&choices)),
    )
    .await
}

/// Menu de modal pré-rempli.
fn modal_menu(id: &str, placeholder: &str, options: &[(&str, String, bool)], max: u8) -> Component {
    let options = options
        .iter()
        .map(|(text, value, chosen)| {
            let mut option = select_option(*text, value.clone());
            option.default = *chosen;
            option
        })
        .collect();
    let mut menu = string_select(id.to_owned(), placeholder, options);
    menu.min_values = Some(if max > 1 { 0 } else { 1 });
    menu.max_values = Some(max);
    menu.required = Some(max == 1);
    Component::SelectMenu(menu)
}

/// Formulaire « Mes améliorations », pré-rempli.
async fn upgrades_modal(ix: &Ix) -> Result<()> {
    let Some(guild) = commands::guild_of(ix).await? else { return Ok(()) };
    if !commands::may_act(ix).await? {
        return Ok(());
    }
    let current = service::upgrades(&ix.ctx.db, &guild, &ix.user_id().to_string()).await?;
    let culture = [
        ("Ventilateur", "fan".to_owned(), current.fan),
        ("Pompe à eau", "pump".to_owned(), current.pump),
        ("Lampe UV", "uv_lamp".to_owned(), current.uv_lamp),
    ];
    let reactors: Vec<(&str, String, bool)> = [(1, "Réacteur I"), (2, "Réacteur II"), (3, "Réacteur III")]
        .into_iter()
        .map(|(n, text)| (text, n.to_string(), current.reactor == n))
        .collect();
    let tools: Vec<(&str, String, bool)> = ["Aucun outil", "1 outil", "2 outils", "3 outils"]
        .into_iter()
        .zip(0..=TOOLS_MAX)
        .map(|(text, n)| (text, n.to_string(), current.tools == n))
        .collect();
    ix.modal(
        cid("upgrades-modal", "me"),
        "Mes améliorations".to_owned(),
        vec![
            label("Culture", Some("Ce que tu as installé"), modal_menu("culture", "Aucune amélioration", &culture, 3)),
            label("Labo", None, modal_menu("reacteur", "Réacteur", &reactors, 1)),
            label("Ouverture de cargo ou de coffre", None, modal_menu("outils", "Outils", &tools, 1)),
        ],
    )
    .await
}

/// Améliorations lues dans le formulaire.
pub fn upgrades_from(culture: &[String], reactor: &[String], tools: &[String]) -> Upgrades {
    let has = |value: &str| culture.iter().any(|v| v == value);
    let number = |values: &[String], fallback| values.first().and_then(|v| v.parse().ok()).unwrap_or(fallback);
    Upgrades {
        fan: has("fan"),
        pump: has("pump"),
        uv_lamp: has("uv_lamp"),
        reactor: number(reactor, 1),
        tools: number(tools, 0),
    }
}

pub async fn modal(ix: &Ix, custom_id: &CustomId<'_>, data: &ModalInteractionData) -> Result<()> {
    if custom_id.action != "upgrades-modal" {
        return Ok(());
    }
    let upgrades =
        upgrades_from(&modal_select(data, "culture"), &modal_select(data, "reacteur"), &modal_select(data, "outils"));
    let changes = commands::UpgradeChanges {
        fan: Some(upgrades.fan),
        pump: Some(upgrades.pump),
        uv_lamp: Some(upgrades.uv_lamp),
        reactor: Some(upgrades.reactor),
        tools: Some(upgrades.tools),
    };
    commands::upgrades(ix, changes).await
}

/// « Relancer » d'un message privé : la personne doit encore être du clan et
/// avoir le droit aux minuteurs sur le serveur du minuteur.
async fn relaunch_from_dm(ix: &Ix, timer_id: &str, guild: &str) -> Result<()> {
    let Some(guild_id) = parse_id::<GuildMarker>(guild) else {
        return ix.reply(Reply::ephemeral("Ce bouton est trop ancien : relance avec `/minuteur relancer`.")).await;
    };
    let ctx = &ix.ctx;
    let user = ix.user_id();
    let roles: Vec<String> = match ctx.cache.member(guild_id, user) {
        Some(member) => member.roles().iter().map(ToString::to_string).collect(),
        None => match ctx.http.guild_member(guild_id, user).await {
            Ok(response) => response.model().await?.roles.iter().map(ToString::to_string).collect(),
            Err(_) => Vec::new(),
        },
    };
    let grants = Grants::load(&ctx.db, guild_id, Holder { roles, ..Holder::default() }).await?;
    if !grants.can(Perm::MinuteurUtiliser) || !grants.in_group() {
        return ix
            .reply(Reply::ephemeral("Tu n'as plus le droit aux minuteurs sur ce serveur : rien n'est relancé."))
            .await;
    }
    match actions::relaunch(ctx, guild, &user.to_string(), timer_id).await? {
        Ok(timer) => ix.reply(Reply::ephemeral(commands::started_text(&timer))).await,
        Err(message) => ix.reply(Reply::ephemeral(message)).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_upgrades_form_reads_back_what_was_chosen() {
        let culture = ["fan".to_owned(), "uv_lamp".to_owned()];
        let upgrades = upgrades_from(&culture, &["3".to_owned()], &["2".to_owned()]);
        assert_eq!(upgrades, Upgrades { fan: true, pump: false, uv_lamp: true, reactor: 3, tools: 2 });
        assert_eq!(upgrades_from(&[], &[], &[]), Upgrades::default());
    }
}
