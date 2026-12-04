//! Boutons, menu et formulaires du panneau « Serveur du clan ».

use super::{
    CYCLE_DAYS,
    commands::{self, Declaration},
    day_of,
    input::{MOMENT_FORMAT, NAME_MAX},
    panel::{self, GOAL_MAX},
    service,
};
use crate::{
    discord::interaction::Ix,
    discord::{
        commands::{modal_select, modal_text},
        components::{label, select_option, string_select, text_input},
    },
    modules::permissions::{self, Perm},
    util::{ids::CustomId, time::DbTime},
};
use anyhow::Result;
use twilight_model::{
    application::interaction::{message_component::MessageComponentInteractionData, modal::ModalInteractionData},
    channel::message::{Component, component::TextInputStyle},
};

/// Champ texte d'une ligne.
fn field(id: &str, placeholder: &str, max: u16, required: bool) -> Component {
    let mut input = text_input(id, TextInputStyle::Short);
    input.placeholder = Some(placeholder.to_owned());
    input.max_length = Some(max);
    input.required = Some(required);
    Component::TextInput(input)
}

pub async fn component(ix: &Ix, custom_id: &CustomId<'_>, data: &MessageComponentInteractionData) -> Result<()> {
    match custom_id.action {
        "declare" => {
            if !permissions::require(ix, Perm::CycleGerer).await? {
                return Ok(());
            }
            let date_help = format!("{MOMENT_FORMAT}, heure de Paris. Vide : estimation de ROB RUN Status");
            ix.modal(
                panel::custom_id("declare-modal"),
                "Déclarer le serveur du clan".to_owned(),
                vec![
                    label("Identifiant du serveur de jeu", None, field("serveur", "EU-0 1810", 20, true)),
                    label("Nom", Some("Facultatif"), field("nom", "Burning Peak", NAME_MAX as u16, false)),
                    label("Ouverture", Some(&date_help), field("ouverture", "01/12/2026 18:00", 20, false)),
                    label(
                        "Wipe",
                        Some("Si tu le connais : il l'emporte sur l'ouverture"),
                        field("wipe", "08/12/2026 18:00", 20, false),
                    ),
                ],
            )
            .await
        }
        "propose" => {
            if !permissions::require(ix, Perm::CycleVoter).await? {
                return Ok(());
            }
            ix.modal(
                panel::custom_id("propose-modal"),
                "Proposer un serveur de jeu".to_owned(),
                vec![
                    label("Identifiant du serveur de jeu", None, field("serveur", "EU-0 1810", 20, true)),
                    label("Nom", Some("Facultatif"), field("nom", "Burning Peak", NAME_MAX as u16, false)),
                ],
            )
            .await
        }
        "goal" => {
            if !permissions::require(ix, Perm::CycleObjectifs).await? {
                return Ok(());
            }
            goal_modal(ix).await
        }
        "vote" => match data.values.first() {
            Some(proposal) => commands::vote(ix, proposal).await,
            None => Ok(()),
        },
        _ => Ok(()),
    }
}

/// Formulaire d'objectif : le jour en cours est choisi d'avance.
async fn goal_modal(ix: &Ix) -> Result<()> {
    let guild = ix.guild_id().map(|id| id.to_string()).unwrap_or_default();
    let today = service::active(&ix.ctx.db, &guild)
        .await?
        .first()
        .and_then(|c| day_of(c.opened_at, c.wipe_at, DbTime::now()))
        .unwrap_or(1);
    let days = (1..=CYCLE_DAYS as u8)
        .map(|day| {
            let mut option = select_option(format!("J{day}"), day.to_string());
            option.default = day == today;
            option
        })
        .collect();
    let mut text = text_input("texte", TextInputStyle::Short);
    text.placeholder = Some("Vide : retire l'objectif".to_owned());
    text.max_length = Some(GOAL_MAX as u16);
    text.required = Some(false);
    ix.modal(
        panel::custom_id("goal-modal"),
        "Objectif du jour".to_owned(),
        vec![
            label("Jour du cycle", None, Component::SelectMenu(string_select("jour".to_owned(), "Jour", days))),
            label("Objectif", None, Component::TextInput(text)),
        ],
    )
    .await
}

pub async fn modal(ix: &Ix, custom_id: &CustomId<'_>, data: &ModalInteractionData) -> Result<()> {
    let text = |id: &str| Some(modal_text(data, id)).filter(|value| !value.trim().is_empty());
    match custom_id.action {
        "declare-modal" => {
            let form = Declaration {
                server: modal_text(data, "serveur"),
                name: text("nom"),
                opened: text("ouverture"),
                wipe: text("wipe"),
            };
            commands::declare(ix, form).await
        }
        "propose-modal" => commands::propose(ix, &modal_text(data, "serveur"), text("nom").as_deref()).await,
        "goal-modal" => {
            let day = modal_select(data, "jour").first().and_then(|day| day.parse().ok()).unwrap_or(0);
            commands::set_goal(ix, day, &modal_text(data, "texte")).await
        }
        _ => Ok(()),
    }
}
