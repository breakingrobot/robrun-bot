//! Publication des annonces sur Discord : message de chaque annonce et sa
//! mise à jour (résumé). Les erreurs Discord sont tracées sans faire échouer
//! l'action qui a précédé.

use super::{
    service::{self, Annonce},
    views,
};
use crate::{
    context::Ctx,
    discord::{
        messages::{self, Outgoing, is_not_found, parse_id},
        site,
    },
    events::Topic,
    util::time::DbTime,
};
use anyhow::Result;
use twilight_model::{channel::message::Component, id::marker::ChannelMarker};

/// Message complet d'une annonce, bouton « Ouvrir sur le site » compris.
pub fn render(ctx: &Ctx, annonce: &Annonce) -> Vec<Component> {
    let mut components = views::message(annonce);
    site::attach_page(ctx, &annonce.guild_id, site::Page::Annonces, &mut components);
    components
}

/// Publie une annonce en attente dans le salon. `false` si un autre passage
/// l'a déjà prise ; une erreur Discord la remet en attente.
pub async fn post(ctx: &Ctx, annonce: &Annonce, channel: &str) -> Result<bool> {
    let Some(channel_id) = parse_id::<ChannelMarker>(channel) else { return Ok(false) };
    if !service::claim(&ctx.db, &annonce.guild_id, &annonce.id, channel, DbTime::now()).await? {
        return Ok(false);
    }
    match messages::send(ctx, channel_id, &Outgoing::components_v2(render(ctx, annonce))).await {
        Ok(message) => {
            service::set_message(&ctx.db, &annonce.guild_id, &annonce.id, &message.id.to_string()).await?;
            Ok(true)
        }
        Err(error) => {
            service::release(&ctx.db, &annonce.guild_id, &annonce.id).await?;
            Err(error)
        }
    }
}

/// Remet à jour le message d'une annonce (résumé) et le site.
pub async fn refresh(ctx: &Ctx, annonce: &Annonce) {
    ctx.events.publish(&annonce.guild_id, Topic::Annonces);
    if let Err(error) = try_refresh(ctx, annonce).await {
        tracing::warn!(guild = %annonce.guild_id, annonce = %annonce.id, ?error, "message d'annonce : mise à jour impossible");
    }
}

async fn try_refresh(ctx: &Ctx, annonce: &Annonce) -> Result<()> {
    let (Some(channel_id), Some(message_id)) = (
        annonce.channel_id.as_deref().and_then(parse_id::<ChannelMarker>),
        annonce.message_id.as_deref().and_then(parse_id),
    ) else {
        return Ok(());
    };
    match messages::edit(ctx, channel_id, message_id, &Outgoing::components_v2(render(ctx, annonce))).await {
        Ok(_) => Ok(()),
        // Message supprimé à la main : l'annonce reste sur le site.
        Err(error) if error.downcast_ref::<twilight_http::Error>().is_some_and(is_not_found) => Ok(()),
        Err(error) => Err(error),
    }
}
