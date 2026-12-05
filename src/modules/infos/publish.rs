//! Publication des panneaux d'information : un message par panneau, édité à
//! chaque changement et republié s'il a disparu. Les erreurs Discord sont
//! tracées sans faire échouer l'action qui a précédé.

use super::{Kind, service, views};
use crate::{
    context::{Context, Ctx},
    discord::messages::{self, Outgoing, parse_id},
    events::Topic,
};
use anyhow::Result;
use twilight_model::id::marker::ChannelMarker;

/// Met à jour les trois panneaux et le site en direct.
pub async fn refresh(ctx: &Ctx, guild: &str) {
    ctx.events.publish(guild, Topic::Infos);
    for kind in Kind::ALL {
        if let Err(error) = refresh_one(ctx, guild, kind).await {
            tracing::warn!(%guild, kind = kind.code(), ?error, "panneau d'information : mise à jour impossible");
        }
    }
}

/// Après une écriture du site : en tâche de fond, pour ne pas faire attendre la réponse.
pub fn refresh_in_background(ctx: &Context, guild: String) {
    let ctx = ctx.clone();
    tokio::spawn(async move { refresh(&ctx, &guild).await });
}

async fn refresh_one(ctx: &Ctx, guild: &str, kind: Kind) -> Result<()> {
    let panel = service::get(&ctx.db, guild, kind).await?;
    let Some(channel_id) = panel.channel_id.as_deref().and_then(parse_id::<ChannelMarker>) else {
        return Ok(());
    };
    let (embed, components) = views::panel(kind, &panel.texts(), ctx.application_id.get());
    let message = Outgoing::embeds(vec![embed]).with_components(components);
    let known = panel.message_id.as_deref().and_then(parse_id);
    if let Some(message_id) = messages::upsert(ctx, channel_id, known, &message).await? {
        service::set_message(&ctx.db, guild, kind, &message_id.to_string()).await?;
    }
    Ok(())
}
