//! Boutons de l'encyclopédie : « Lancer en op » sur la fiche d'un braquage
//! ouvre le formulaire de création d'op (type braquage, titre pré-rempli).
//! La création elle-même reste celle des ops (droit, journal, publication).

use super::{Kind, commands::guild_of, service};
use crate::{
    discord::interaction::{Ix, Reply},
    modules::{
        ops,
        permissions::{self, Perm},
    },
    util::ids::CustomId,
};
use anyhow::Result;

pub async fn component(ix: &Ix, custom_id: &CustomId<'_>) -> Result<()> {
    match custom_id.action {
        "op" => launch_op(ix, custom_id.id).await,
        _ => Ok(()),
    }
}

/// Le `custom_id` vient du client : droit et serveur revérifiés au clic.
async fn launch_op(ix: &Ix, fiche_id: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::OpCreer).await? {
        return Ok(());
    }
    match service::get(&ix.ctx.db, &guild, fiche_id).await? {
        Some(fiche) if fiche.kind() == Kind::Braquage => {
            ops::interactions::create_modal_titled(ix, ops::Kind::Braquage, Some(&fiche.name)).await
        }
        _ => ix.reply(Reply::ephemeral("Ce braquage n'existe plus dans l'encyclopédie de ce serveur.")).await,
    }
}
