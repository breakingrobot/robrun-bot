//! Menus « Détail d'un bâtiment » et « Détail d'un braquage ou événement » du
//! panneau : la fiche complète, en éphémère. Le droit est revérifié au clic
//! (le panneau est visible de tous ceux qui voient le salon) et la cible
//! relue en base (la valeur vient du client).

use super::{commands, service};
use crate::{
    discord::interaction::{Ix, Reply},
    modules::permissions::{self, Perm},
    util::ids::CustomId,
};
use anyhow::Result;
use twilight_model::application::interaction::message_component::MessageComponentInteractionData;

pub async fn component(ix: &Ix, custom_id: &CustomId<'_>, data: &MessageComponentInteractionData) -> Result<()> {
    if custom_id.action != "detail" {
        return Ok(());
    }
    if !permissions::require(ix, Perm::EncyclopedieConsulter).await? {
        return Ok(());
    }
    let Some(slug) = data.values.first() else { return Ok(()) };
    match service::target(&ix.ctx.db, slug).await? {
        Some(target) => commands::reply_detail(ix, &target).await,
        None => {
            ix.reply(Reply::ephemeral("Cette cible n'est plus sur ROB RUN Wiki : le panneau va se mettre à jour."))
                .await
        }
    }
}
