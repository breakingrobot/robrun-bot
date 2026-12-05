//! Boutons, menus et formulaires des cibles de raid : « Nouvelle cible » du
//! panneau (formulaire avec captures), statut, intérêt, correction, clan et
//! notes, conversion en op depuis chaque fiche.

use super::{
    CLAN_MAX, Form, MAX_CAPTURES, MIN_CAPTURES, NAME_MAX, NOTES_MAX, Status, actions, commands, may_edit,
    service::{self, Cible},
    views::{self, cid},
};
use crate::{
    discord::{
        commands::modal_text,
        components::{label, text_input},
        interaction::{Ix, Reply},
    },
    modules::permissions::{self, Perm},
    util::{format::truncate, ids::CustomId},
};
use anyhow::Result;
use twilight_model::{
    application::interaction::{
        message_component::MessageComponentInteractionData,
        modal::{ModalInteractionComponent, ModalInteractionData},
    },
    channel::{
        Attachment,
        message::{
            Component,
            component::{FileUpload, TextInputStyle},
        },
    },
};

/// Champ texte, avec une valeur de départ.
/// Champ du district : nom et niveau (« Fall Rock T2 »).
const DISTRICT_HINT: &str = "Nom et niveau tels qu'affichés en jeu (niveau inutile si le district est connu)";
const DISTRICT_MAX: u16 = crate::modules::raid::districts::NAME_MAX as u16 + 3;

fn field(id: &str, placeholder: &str, value: Option<String>, max: u16, required: bool) -> Component {
    let style = if max > 100 { TextInputStyle::Paragraph } else { TextInputStyle::Short };
    let mut input = text_input(id, style);
    input.placeholder = (!placeholder.is_empty()).then(|| placeholder.to_owned());
    input.value = value.filter(|v| !v.is_empty());
    input.max_length = Some(max);
    input.required = Some(required);
    Component::TextInput(input)
}

pub async fn component(ix: &Ix, custom_id: &CustomId<'_>, data: &MessageComponentInteractionData) -> Result<()> {
    match custom_id.action {
        "new" => new_target(ix).await,
        "new-cycle" => match data.values.first() {
            Some(cycle) => creation_modal(ix, cycle).await,
            None => Ok(()),
        },
        "status" => match data.values.first().and_then(|code| Status::from_code(code)) {
            Some(status) => commands::set_status(ix, custom_id.id, status).await,
            None => Ok(()),
        },
        "vote" => commands::vote(ix, custom_id.id).await,
        "edit" => edit_modal(ix, custom_id.id).await,
        "info" => info_modal(ix, custom_id.id).await,
        "op" => op_modal(ix, custom_id.id).await,
        _ => Ok(()),
    }
}

/// « Nouvelle cible » : le formulaire, après le choix du serveur de jeu s'il y en a plusieurs.
async fn new_target(ix: &Ix) -> Result<()> {
    let Some(guild) = commands::guild_of(ix).await? else { return Ok(()) };
    if !commands::may_act(ix).await? {
        return Ok(());
    }
    match commands::cycle_choices(ix, &guild).await?.as_slice() {
        [] => commands::say(ix, super::NO_CYCLE).await,
        [(cycle, _)] => creation_modal(ix, cycle).await,
        cycles => {
            ix.reply(Reply::ephemeral("Sur quel serveur de jeu ?").with_components(views::cycle_menu(cycles))).await
        }
    }
}

/// Formulaire guidé : captures d'abord, puis nom et emplacement. Clan et notes
/// se complètent depuis la fiche (un formulaire tient cinq champs).
async fn creation_modal(ix: &Ix, cycle: &str) -> Result<()> {
    let upload = Component::FileUpload(FileUpload {
        id: None,
        custom_id: "captures".to_owned(),
        min_values: Some(MIN_CAPTURES as u8),
        max_values: Some(MAX_CAPTURES as u8),
        required: Some(true),
    });
    ix.modal(
        cid("new-modal", cycle),
        "Nouvelle cible".to_owned(),
        vec![
            label("Captures", Some("1 à 4 images de la base, 5 Mo chacune"), upload),
            label("Nom", Some("Titre de la fiche"), field("nom", "Entrepôt du port", None, NAME_MAX as u16, true)),
            label("District", Some(DISTRICT_HINT), field("district", "Fall Rock T2", None, DISTRICT_MAX, true)),
            label("Colonie", Some("1 à 51"), field("colonie", "12", None, 2, true)),
        ],
    )
    .await
}

/// Cible ouverte que la personne peut modifier, ou réponse qui dit pourquoi pas.
async fn editable(ix: &Ix, id: &str) -> Result<Option<Cible>> {
    let Some(guild) = commands::guild_of(ix).await? else { return Ok(None) };
    if !commands::may_act(ix).await? {
        return Ok(None);
    }
    let Some(cible) = service::get(&ix.ctx.db, &guild, id).await? else {
        commands::say(ix, actions::NO_CIBLE).await?;
        return Ok(None);
    };
    let manager = permissions::can(ix, Perm::CibleGerer).await?;
    if let Err(message) = may_edit(&ix.user_id().to_string(), &cible.created_by, manager, !cible.is_open()) {
        commands::say(ix, message).await?;
        return Ok(None);
    }
    Ok(Some(cible))
}

/// Correction du nom et de l'emplacement, pré-remplie.
async fn edit_modal(ix: &Ix, id: &str) -> Result<()> {
    let Some(cible) = editable(ix, id).await? else { return Ok(()) };
    ix.modal(
        cid("edit-modal", &cible.id),
        truncate(&format!("Modifier : {}", cible.name), 45),
        vec![
            label("Nom", None, field("nom", "", Some(cible.name.clone()), NAME_MAX as u16, true)),
            label(
                "District",
                Some("Nom et niveau tels qu'affichés en jeu ; vide : inchangé"),
                field("district", &cible.place(), cible.named_district().map(|d| d.label()), DISTRICT_MAX, false),
            ),
            label("Colonie", Some("1 à 51"), field("colonie", "", Some(cible.colony.to_string()), 2, true)),
        ],
    )
    .await
}

/// Clan et notes, pré-remplis.
async fn info_modal(ix: &Ix, id: &str) -> Result<()> {
    let Some(cible) = editable(ix, id).await? else { return Ok(()) };
    ix.modal(
        cid("info-modal", &cible.id),
        truncate(&format!("Clan et notes : {}", cible.name), 45),
        vec![
            label(
                "Clan",
                Some("Tag ou nom, facultatif"),
                field("clan", "", cible.clan.clone(), CLAN_MAX as u16, false),
            ),
            label(
                "Notes",
                Some("Défenses vues, accès, horaires"),
                field("notes", "", cible.notes.clone(), NOTES_MAX as u16, false),
            ),
        ],
    )
    .await
}

/// Date et heure de l'op, pour qui peut créer une op.
async fn op_modal(ix: &Ix, id: &str) -> Result<()> {
    let Some(guild) = commands::guild_of(ix).await? else { return Ok(()) };
    if !(commands::may_act(ix).await? && permissions::require(ix, Perm::OpCreer).await?) {
        return Ok(());
    }
    let Some(cible) = service::get(&ix.ctx.db, &guild, id).await? else {
        return commands::say(ix, actions::NO_CIBLE).await;
    };
    if !cible.is_open() {
        return commands::say(ix, super::CLOSED).await;
    }
    let today = crate::util::time::DbTime::now().paris().strftime("%d/%m/%Y").to_string();
    ix.modal(
        cid("op-modal", &cible.id),
        truncate(&format!("Op sur {}", cible.name), 45),
        vec![
            label("Date", Some("JJ/MM/AAAA, heure de Paris"), field("date", "", Some(today), 10, true)),
            label("Heure", Some("HH:MM"), field("heure", "21:00", None, 5, true)),
        ],
    )
    .await
}

/// Pièces jointes envoyées dans le champ `custom_id` d'un formulaire.
fn modal_files(data: &ModalInteractionData, custom_id: &str) -> Vec<Attachment> {
    fn ids<'a>(
        components: &'a [ModalInteractionComponent],
        custom_id: &str,
    ) -> Option<&'a [twilight_model::id::Id<twilight_model::id::marker::AttachmentMarker>]> {
        components.iter().find_map(|component| match component {
            ModalInteractionComponent::Label(inner) => ids(std::slice::from_ref(&inner.component), custom_id),
            ModalInteractionComponent::ActionRow(row) => ids(&row.components, custom_id),
            ModalInteractionComponent::FileUpload(upload) if upload.custom_id == custom_id => Some(&upload.values),
            _ => None,
        })
    }
    let Some(resolved) = &data.resolved else { return Vec::new() };
    ids(&data.components, custom_id)
        .unwrap_or_default()
        .iter()
        .filter_map(|id| resolved.attachments.get(id).cloned())
        .collect()
}

pub async fn modal(ix: &Ix, custom_id: &CustomId<'_>, data: &ModalInteractionData) -> Result<()> {
    let number = |id: &str| modal_text(data, id).trim().parse::<i64>().ok();
    match custom_id.action {
        "new-modal" => {
            let (name, district) = (modal_text(data, "nom"), modal_text(data, "district"));
            let form = Form {
                name: &name,
                district: Some(&district),
                tier: None,
                colony: number("colonie"),
                clan: "",
                notes: "",
            };
            commands::create(ix, Some(custom_id.id), &form, modal_files(data, "captures")).await
        }
        "edit-modal" | "info-modal" => {
            let Some(guild) = commands::guild_of(ix).await? else { return Ok(()) };
            let Some(cible) = service::get(&ix.ctx.db, &guild, custom_id.id).await? else {
                return commands::say(ix, actions::NO_CIBLE).await;
            };
            // « Modifier » envoie nom et emplacement, « Clan et notes » le reste : ce qui
            // n'est pas dans le formulaire garde sa valeur.
            let editing = custom_id.action == "edit-modal";
            let text = |id: &str, old: &Option<String>| {
                let in_form = editing == (id == "nom");
                if in_form { modal_text(data, id) } else { old.clone().unwrap_or_default() }
            };
            let name = text("nom", &Some(cible.name.clone()));
            let (clan, notes) = (text("clan", &cible.clan), text("notes", &cible.notes));
            // District vide (ou formulaire « Clan et notes ») : celui de la fiche reste.
            let district = if editing { modal_text(data, "district") } else { String::new() };
            let form = Form {
                name: &name,
                district: Some(district.as_str()).filter(|d| !d.trim().is_empty()),
                tier: None,
                colony: if editing { number("colonie") } else { Some(cible.colony) },
                clan: &clan,
                notes: &notes,
            };
            commands::update(ix, &cible.id, &form).await
        }
        "op-modal" => {
            let date = modal_text(data, "date");
            commands::convert(ix, custom_id.id, Some(&date), &modal_text(data, "heure")).await
        }
        _ => Ok(()),
    }
}
