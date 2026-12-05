//! Publication des minuteurs sur Discord : tableau du clan et message privé
//! d'échéance. Les erreurs Discord sont tracées sans faire échouer l'action
//! qui a précédé.

use super::{config, service, service::Timer, views};
use crate::{
    context::Ctx,
    discord::{
        messages::{self, Outgoing, parse_id},
        site,
    },
    events::Topic,
    modules::notifications::{self, Kind, send::Notice},
};
use anyhow::Result;
use twilight_model::id::marker::{ChannelMarker, GuildMarker};

/// Met à jour le tableau du clan (republié s'il a disparu) et le site.
pub async fn refresh_panel(ctx: &Ctx, guild: &str) {
    ctx.events.publish(guild, Topic::Minuteurs);
    if let Err(error) = try_refresh_panel(ctx, guild).await {
        tracing::warn!(%guild, ?error, "tableau des minuteurs : mise à jour impossible");
    }
}

async fn try_refresh_panel(ctx: &Ctx, guild: &str) -> Result<()> {
    let settings = config::get(&ctx.db, guild).await?;
    let Some(channel_id) = settings.channel_id.as_deref().and_then(parse_id::<ChannelMarker>) else {
        return Ok(());
    };
    let mut components = views::panel(&service::clan(&ctx.db, guild).await?);
    site::attach_page(ctx, guild, site::Page::Minuteurs, &mut components);
    let known = settings.panel_message_id.as_deref().and_then(parse_id);
    if let Some(message_id) = messages::upsert(ctx, channel_id, known, &Outgoing::components_v2(components)).await? {
        config::set_panel_message(&ctx.db, guild, &message_id.to_string()).await?;
    }
    Ok(())
}

/// Message privé d'échéance avec « Relancer ». C'est le seul envoi aux
/// personnes du module : il passe par les notifications personnelles (type
/// « minuteur »), qui appliquent le réglage du propriétaire (message privé ou
/// rien, heures de silence). Le type n'a pas de salon : une mention devient un
/// message privé. Messages privés fermés ou erreur Discord : tracé, sans relance.
pub async fn notify_due(ctx: &Ctx, timer: &Timer) {
    let guild_name =
        parse_id::<GuildMarker>(&timer.guild_id).and_then(|id| ctx.cache.guild(id)).map(|g| g.name().to_owned());
    let message = Outgoing::components_v2(views::due_message(timer, guild_name.as_deref()));
    let owner = std::slice::from_ref(&timer.user_id);
    let notice = Notice::dm_only(message);
    if let Err(error) = notifications::send::deliver(ctx, &timer.guild_id, Kind::ProductionTimer, owner, &notice).await
    {
        tracing::warn!(user_id = %timer.user_id, ?error, "minuteur : notification impossible");
    }
}
