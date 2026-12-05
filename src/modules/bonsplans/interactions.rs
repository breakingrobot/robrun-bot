//! Boutons, menus et formulaires des bons plans : proposer depuis le panneau,
//! parcourir par catégorie, ouvrir une fiche, voter, relire, retirer.

use super::{
    BODY_MAX, Category, LINK_MAX, REASON_MAX, TITLE_MAX,
    actions::{Decision, Input},
    commands,
    views::cid,
};
use crate::{
    discord::{
        commands::{modal_select, modal_text},
        components::{self, label, select_option, string_select, text_input},
        interaction::Ix,
    },
    modules::permissions::{self, Perm},
    util::ids::CustomId,
};
use anyhow::Result;
use twilight_model::{
    application::interaction::{message_component::MessageComponentInteractionData, modal::ModalInteractionData},
    channel::message::{Component, component::TextInputStyle},
};

/// Champ texte, vide au départ.
fn field(id: &str, style: TextInputStyle, placeholder: &str, max: usize, required: bool) -> Component {
    let mut input = text_input(id, style);
    input.placeholder = (!placeholder.is_empty()).then(|| placeholder.to_owned());
    input.max_length = Some(max as u16);
    input.required = Some(required);
    Component::TextInput(input)
}

pub async fn component(ix: &Ix, custom_id: &CustomId<'_>, data: &MessageComponentInteractionData) -> Result<()> {
    let picked = data.values.first().map(String::as_str);
    match custom_id.action {
        "propose" => propose_modal(ix).await,
        "browse" => commands::browse(ix, None, false).await,
        "review" => commands::waiting(ix, false).await,
        "category" => commands::browse(ix, picked.and_then(Category::from_code), true).await,
        "open" => match picked {
            Some(id) => commands::show(ix, id, true).await,
            None => Ok(()),
        },
        "vote" => commands::vote(ix, custom_id.id, true).await,
        "validate" => commands::review(ix, custom_id.id, Decision::Validate, true).await,
        "refuse" => refuse_modal(ix, custom_id.id).await,
        "withdraw" => commands::withdraw(ix, custom_id.id, true).await,
        _ => Ok(()),
    }
}

/// Formulaire de proposition, ouvert seulement à qui peut proposer.
async fn propose_modal(ix: &Ix) -> Result<()> {
    if commands::guild_of(ix).await?.is_none() || !commands::may_act(ix).await? {
        return Ok(());
    }
    let options = Category::ALL
        .iter()
        .map(|c| {
            let mut option = select_option(c.label(), c.code());
            option.emoji = Some(components::emoji(c.emoji()));
            option
        })
        .collect();
    ix.modal(
        cid("propose-modal", "panel"),
        "Proposer un bon plan".to_owned(),
        vec![
            label("Titre", None, field("titre", TextInputStyle::Short, "Revente au port le soir", TITLE_MAX, true)),
            label(
                "Catégorie",
                None,
                Component::SelectMenu(string_select("categorie".to_owned(), "Catégorie", options)),
            ),
            label(
                "Le bon plan",
                Some("Explique-le pour qu'un nouveau le comprenne"),
                field("texte", TextInputStyle::Paragraph, "", BODY_MAX, true),
            ),
            label(
                "Lien",
                Some("Facultatif : https vers une capture ou une source"),
                field("lien", TextInputStyle::Short, "https://", LINK_MAX, false),
            ),
        ],
    )
    .await
}

/// Formulaire de refus (motif facultatif), ouvert seulement au staff.
async fn refuse_modal(ix: &Ix, id: &str) -> Result<()> {
    if commands::guild_of(ix).await?.is_none() || !permissions::require(ix, Perm::BonPlanValider).await? {
        return Ok(());
    }
    ix.modal(
        cid("refuse-modal", id),
        "Refuser le bon plan".to_owned(),
        vec![label(
            "Motif",
            Some("Facultatif, montré à l'auteur"),
            field("motif", TextInputStyle::Paragraph, "", REASON_MAX, false),
        )],
    )
    .await
}

pub async fn modal(ix: &Ix, custom_id: &CustomId<'_>, data: &ModalInteractionData) -> Result<()> {
    match custom_id.action {
        "propose-modal" => {
            let (title, body, link) = (modal_text(data, "titre"), modal_text(data, "texte"), modal_text(data, "lien"));
            let category = modal_select(data, "categorie").into_iter().next().unwrap_or_default();
            let input = Input { title: &title, body: &body, category: &category, link: Some(&link) };
            commands::propose(ix, input).await
        }
        "refuse-modal" => {
            let reason = modal_text(data, "motif");
            commands::review(ix, custom_id.id, Decision::Refuse(Some(&reason)), false).await
        }
        _ => Ok(()),
    }
}
