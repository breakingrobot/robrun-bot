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

/// Menus servis : `wiki:detail:buildings`, `wiki:detail:heists`, et
/// `wiki:detail:menu`, l'unique menu d'un panneau pas encore mis à jour.
fn serves(custom_id: &CustomId<'_>) -> bool {
    custom_id.namespace == super::views::NAMESPACE && custom_id.action == "detail"
}

pub async fn component(ix: &Ix, custom_id: &CustomId<'_>, data: &MessageComponentInteractionData) -> Result<()> {
    if !serves(custom_id) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::ids::decode_custom_id;

    // Relecture #30, point 7 : un panneau d'avant les deux menus (un seul,
    // `wiki:detail:menu`) reste servi jusqu'à sa mise à jour.
    #[test]
    fn the_old_single_menu_is_still_served() {
        for raw in ["wiki:detail:menu", "wiki:detail:buildings", "wiki:detail:heists"] {
            assert!(serves(&decode_custom_id(raw).expect("identifiant lisible")), "{raw}");
        }
        assert!(!serves(&decode_custom_id("wiki:other:menu").unwrap()));
    }
}
