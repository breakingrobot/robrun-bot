//! Formulaires des annonces : résumé (`/annonces resume`), annonce du staff
//! (`/annonces publier`).

use super::{commands, staff, views};
use crate::{
    discord::{commands::modal_text, interaction::Ix},
    util::ids::CustomId,
};
use anyhow::Result;
use twilight_model::application::interaction::modal::ModalInteractionData;

pub async fn modal(ix: &Ix, custom_id: &CustomId<'_>, data: &ModalInteractionData) -> Result<()> {
    match custom_id.action {
        "summary" => commands::save_summary(ix, custom_id.id, &modal_text(data, views::SUMMARY_FIELD)).await,
        staff::MODAL_ACTION => staff::commands::submit(ix, custom_id, data).await,
        _ => Ok(()),
    }
}
