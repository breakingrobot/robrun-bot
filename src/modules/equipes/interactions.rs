//! Boutons, menus et fenêtres du panneau des équipes et de ses réponses.

use super::{
    actions, panel,
    service::{self, NAME_MAX, Role, SLOT_MAX},
    views::{self, cid},
};
use crate::{
    discord::{
        commands::{modal_select, modal_text},
        components::{label, select_option, string_select, text_input},
        interaction::{GUILD_ONLY, Ix, Reply},
    },
    util::ids::CustomId,
};
use anyhow::Result;
use twilight_model::{
    application::interaction::{message_component::MessageComponentInteractionData, modal::ModalInteractionData},
    channel::message::{Component, component::TextInputStyle},
};

pub use views::NAMESPACE;

/// Valeur « équipe:membre » d'un menu.
fn team_and_user(value: &str) -> Option<(&str, &str)> {
    value.split_once(':').filter(|(team, user)| !team.is_empty() && !user.is_empty())
}

pub async fn component(ix: &Ix, custom_id: &CustomId<'_>, data: &MessageComponentInteractionData) -> Result<()> {
    let picked = data.values.first().map(String::as_str);
    match (custom_id.action, picked) {
        ("join", _) => join_menu(ix).await,
        ("leave", _) => actions::leave(ix, None).await,
        ("create", _) => create_modal(ix).await,
        ("mine", _) => actions::my_teams(ix).await,
        ("reserve", _) => actions::reserve(ix, None).await,
        ("slot", _) => slot_modal(ix).await,
        ("staff", _) => actions::staff(ix).await,
        ("join-t", Some(team_id)) => actions::join(ix, team_id, Role::Titulaire).await,
        ("join-r", Some(team_id)) => actions::join(ix, team_id, Role::Remplacant).await,
        ("leave-pick", Some(team_id)) => actions::leave(ix, Some(team_id)).await,
        ("reserve-pick", Some(cycle_id)) => actions::reserve(ix, Some(cycle_id)).await,
        ("captain", Some(value)) => match team_and_user(value) {
            Some((team_id, user)) => actions::set_captain(ix, team_id, user).await,
            None => Ok(()),
        },
        ("remove", Some(value)) => match team_and_user(value) {
            Some((team_id, user)) => actions::remove(ix, team_id, user).await,
            None => Ok(()),
        },
        ("edit", _) => edit_modal(ix, custom_id.id).await,
        ("delete", Some(team_id)) => actions::ask_delete(ix, team_id).await,
        ("delete-ok", _) => actions::delete(ix, custom_id.id).await,
        ("autofill", _) => actions::autofill(ix).await,
        ("renew", _) => actions::renew(ix, Some(custom_id.id)).await,
        _ => Ok(()),
    }
}

pub async fn modal(ix: &Ix, custom_id: &CustomId<'_>, data: &ModalInteractionData) -> Result<()> {
    match custom_id.action {
        "create-modal" => {
            let cycle = modal_select(data, "cycle").into_iter().next();
            actions::create(ix, cycle.as_deref(), &modal_text(data, "nom"), &modal_text(data, "couleur")).await
        }
        "edit-modal" => {
            let name = modal_text(data, "nom");
            let color = modal_text(data, "couleur");
            actions::edit(ix, custom_id.id, Some(&name), Some(&color)).await
        }
        "slot-modal" => actions::set_slot(ix, &modal_text(data, "creneau")).await,
        _ => Ok(()),
    }
}

async fn join_menu(ix: &Ix) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    let boards = panel::boards(&ix.ctx.db, &guild_id.to_string()).await?;
    if boards.is_empty() {
        return ix.reply(Reply::ephemeral(actions::NO_CYCLE)).await;
    }
    actions::reply(ix, views::join_menu(&boards, &ix.user_id().to_string())).await
}

/// Champ texte d'une fenêtre.
fn field(id: &str, value: Option<&str>, placeholder: &str, max: u16, required: bool) -> Component {
    let mut input = text_input(id, TextInputStyle::Short);
    input.value = value.filter(|v| !v.is_empty()).map(str::to_owned);
    input.placeholder = Some(placeholder.to_owned());
    input.max_length = Some(max);
    input.required = Some(required);
    Component::TextInput(input)
}

async fn create_modal(ix: &Ix) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    let boards = panel::boards(&ix.ctx.db, &guild_id.to_string()).await?;
    if boards.is_empty() {
        return ix.reply(Reply::ephemeral(actions::NO_CYCLE)).await;
    }
    let mut components = vec![
        label("Nom de l'équipe", None, field("nom", None, "Les Perceurs", NAME_MAX as u16, true)),
        label("Couleur", Some("Hexadécimal, facultatif"), field("couleur", None, "#FF8800", 7, false)),
    ];
    // Plusieurs serveurs de jeu en cours : la fenêtre demande lequel.
    if boards.len() > 1 {
        let options =
            boards.iter().take(25).map(|b| select_option(b.cycle.label.clone(), b.cycle.id.clone())).collect();
        let select = string_select("cycle".to_owned(), "Serveur de jeu…", options);
        components.push(label("Serveur de jeu", None, Component::SelectMenu(select)));
    }
    ix.modal(cid("create-modal", "panel"), "Créer une équipe".to_owned(), components).await
}

async fn edit_modal(ix: &Ix, team_id: &str) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    let Some(team) = service::team(&ix.ctx.db, &guild_id.to_string(), team_id).await? else {
        return ix.reply(Reply::ephemeral("Équipe introuvable.")).await;
    };
    let color = team.color.map(views::color_hex);
    ix.modal(
        cid("edit-modal", &team.id),
        format!("Modifier {}", team.name),
        vec![
            label("Nom de l'équipe", None, field("nom", Some(&team.name), "Les Perceurs", NAME_MAX as u16, true)),
            label(
                "Couleur",
                Some("Hexadécimal ; vide : pas de couleur"),
                field("couleur", color.as_deref(), "#FF8800", 7, false),
            ),
        ],
    )
    .await
}

async fn slot_modal(ix: &Ix) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    let user = ix.user_id().to_string();
    let current = service::slots(&ix.ctx.db, &guild_id.to_string()).await?.remove(&user);
    ix.modal(
        cid("slot-modal", "me"),
        "Mon créneau habituel".to_owned(),
        vec![label(
            "Quand joues-tu d'habitude ?",
            Some("Texte libre ; vide : retire ton créneau"),
            field("creneau", current.as_deref(), "21 h - 1 h", SLOT_MAX as u16, false),
        )],
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::team_and_user;

    #[test]
    fn menu_values_carry_the_team_and_the_member() {
        assert_eq!(team_and_user("t1:42"), Some(("t1", "42")));
        assert_eq!(team_and_user("t1:"), None);
        assert_eq!(team_and_user("sans-separateur"), None);
    }
}
