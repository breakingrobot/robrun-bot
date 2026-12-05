//! Boutons, menus et formulaires de l'alerte raid : alerte en un clic depuis
//! le panneau, base de son équipe, rôle Défense, « J'arrive » et clôture.

use super::{
    ATTACKER_MAX, Outcome, PLOT_MAX, actions, commands, may_close,
    service::{self},
    views::{self, cid},
};
use crate::{
    discord::{
        commands::{modal_select, modal_text},
        components::{self, label, row, select_option, string_select, text_input},
        interaction::{Ix, Reply},
    },
    modules::permissions::{self, Perm},
    util::{format::truncate, ids::CustomId},
};
use anyhow::Result;
use twilight_model::{
    application::interaction::{message_component::MessageComponentInteractionData, modal::ModalInteractionData},
    channel::message::{Component, component::TextInputStyle},
};

/// Champ texte d'une ligne, avec une valeur de départ.
fn field(id: &str, placeholder: &str, value: Option<String>, max: u16, required: bool) -> Component {
    let mut input = text_input(id, TextInputStyle::Short);
    input.placeholder = Some(placeholder.to_owned());
    input.value = value.filter(|v| !v.is_empty());
    input.max_length = Some(max);
    input.required = Some(required);
    Component::TextInput(input)
}

pub async fn component(ix: &Ix, custom_id: &CustomId<'_>, data: &MessageComponentInteractionData) -> Result<()> {
    match custom_id.action {
        "alert" => commands::alert(ix, None).await,
        "alert-base" => match data.values.first() {
            Some(base) => commands::alert(ix, Some(base)).await,
            None => Ok(()),
        },
        "base" => choose_team(ix).await,
        "base-team" => match data.values.first() {
            Some(team) => base_modal(ix, team).await,
            None => Ok(()),
        },
        "defense" => commands::toggle_defense(ix).await,
        "respond" => commands::respond(ix, custom_id.id).await,
        "close" => close_modal(ix, custom_id.id).await,
        _ => Ok(()),
    }
}

/// « Base de mon équipe » : le formulaire de l'équipe où la personne est
/// titulaire ; le choix s'il y en a plusieurs (ou pour le staff, toutes).
async fn choose_team(ix: &Ix) -> Result<()> {
    let Some(guild) = commands::guild_of(ix).await? else { return Ok(()) };
    if !commands::may_act(ix).await? {
        return Ok(());
    }
    let mut teams = service::titular_teams(&ix.ctx.db, &guild, &ix.user_id().to_string()).await?;
    if permissions::can(ix, Perm::RaidGerer).await? {
        for cycle in crate::modules::cycle::service::active(&ix.ctx.db, &guild).await? {
            for team in crate::modules::equipes::service::board(&ix.ctx.db, &guild, &cycle.id).await? {
                if !teams.iter().any(|(id, _)| *id == team.id) {
                    teams.push((team.id, team.name));
                }
            }
        }
    }
    match teams.as_slice() {
        [] => commands::say(ix, actions::NOT_TITULAR).await,
        [(team, _)] => base_modal(ix, team).await,
        _ => {
            let options = teams.iter().take(25).map(|(id, name)| select_option(truncate(name, 100), id)).collect();
            let menu = string_select(cid("base-team", "panel"), "Équipe", options);
            ix.reply(
                Reply::ephemeral("Base de quelle équipe ?")
                    .with_components(vec![row(vec![Component::SelectMenu(menu)])]),
            )
            .await
        }
    }
}

/// Formulaire de la base d'une équipe, pré-rempli avec la base déjà déclarée.
async fn base_modal(ix: &Ix, team_id: &str) -> Result<()> {
    let guild = ix.guild_id().map(|id| id.to_string()).unwrap_or_default();
    let known = service::bases(&ix.ctx.db, &guild).await?.into_iter().find(|b| b.team_id == team_id);
    let value = |pick: fn(&service::Base) -> String| known.as_ref().map(pick);
    ix.modal(
        cid("base-modal", team_id),
        known
            .as_ref()
            .map_or_else(|| "Base de l'équipe".to_owned(), |b| truncate(&format!("Base de {}", b.team_name), 45)),
        vec![
            label("District", Some("1 à 10"), field("district", "3", value(|b| b.district.to_string()), 2, true)),
            label("Colonie", Some("1 à 51"), field("colonie", "12", value(|b| b.colony.to_string()), 2, true)),
            label(
                "Terrain",
                Some("Numéro de terrain, tel que vous le notez"),
                field("terrain", "7", value(|b| b.plot.clone()), PLOT_MAX as u16, true),
            ),
        ],
    )
    .await
}

/// Formulaire de clôture, ouvert seulement à qui peut clore.
async fn close_modal(ix: &Ix, alert_id: &str) -> Result<()> {
    let Some(guild) = commands::guild_of(ix).await? else { return Ok(()) };
    if !commands::may_act(ix).await? {
        return Ok(());
    }
    let Some(alert) = service::get(&ix.ctx.db, &guild, alert_id).await? else {
        return commands::say(ix, actions::NO_ALERT).await;
    };
    if !alert.is_open() {
        return commands::say(ix, "Cette alerte est déjà close.").await;
    }
    let responders = service::responders(&ix.ctx.db, &guild, alert_id).await?;
    let manager = permissions::can(ix, Perm::RaidGerer).await?;
    if !may_close(&ix.user_id().to_string(), &alert.raised_by, &responders, manager) {
        return commands::say(
            ix,
            "Seuls qui a lancé l'alerte, un défenseur (« J'arrive ») ou un Lieutenant peuvent la clore.",
        )
        .await;
    }
    let outcomes = Outcome::ALL
        .iter()
        .map(|o| {
            let mut option = select_option(o.label(), o.code());
            option.emoji = Some(components::emoji(o.emoji()));
            option
        })
        .collect();
    ix.modal(
        cid("close-modal", alert_id),
        truncate(&format!("Clore : {}", views::alert_title(&alert)), 45),
        vec![
            label("Issue", None, Component::SelectMenu(string_select("issue".to_owned(), "Issue du raid", outcomes))),
            label(
                "Clan attaquant",
                Some("Facultatif : tag ou nom"),
                field("attaquant", "", None, ATTACKER_MAX as u16, false),
            ),
        ],
    )
    .await
}

pub async fn modal(ix: &Ix, custom_id: &CustomId<'_>, data: &ModalInteractionData) -> Result<()> {
    match custom_id.action {
        "base-modal" => {
            let number = |id: &str| modal_text(data, id).trim().parse::<i64>().ok();
            let (Some(district), Some(colony)) = (number("district"), number("colonie")) else {
                return ix.reply(Reply::ephemeral("District et colonie sont des nombres.")).await;
            };
            let plot = modal_text(data, "terrain");
            commands::save_base(ix, Some(custom_id.id), (district, colony, &plot)).await
        }
        "close-modal" => {
            let outcome = modal_select(data, "issue")
                .first()
                .and_then(|code| Outcome::from_code(code))
                .unwrap_or(Outcome::Repousse);
            let attacker = modal_text(data, "attaquant");
            commands::close(ix, custom_id.id, outcome, Some(&attacker)).await
        }
        _ => Ok(()),
    }
}
