//! Publication des bons plans sur Discord : panneau du salon. Les erreurs
//! Discord sont tracées sans faire échouer l'action qui a précédé.

use super::{
    Status, config,
    service::{self, Filter},
    views,
};
use crate::{
    context::Ctx,
    discord::{
        messages::{self, Outgoing, parse_id},
        site,
    },
    events::Topic,
};
use anyhow::Result;
use twilight_model::id::marker::ChannelMarker;

/// Met à jour le panneau (republié s'il a disparu) et le site en direct.
pub async fn refresh(ctx: &Ctx, guild: &str) {
    ctx.events.publish(guild, Topic::BonsPlans);
    if let Err(error) = try_refresh_panel(ctx, guild).await {
        tracing::warn!(%guild, ?error, "panneau des bons plans : mise à jour impossible");
    }
}

async fn try_refresh_panel(ctx: &Ctx, guild: &str) -> Result<()> {
    let settings = config::get(&ctx.db, guild).await?;
    let Some(channel_id) = settings.channel_id.as_deref().and_then(parse_id::<ChannelMarker>) else {
        return Ok(());
    };
    let top = Filter { status: Some(Status::Valide), limit: Some(views::PANEL_TOP), ..Filter::default() };
    let top = service::list(&ctx.db, guild, &top).await?;
    let waiting = service::waiting(&ctx.db, guild).await?;
    let mut components = views::panel(&top, waiting);
    site::attach_page(ctx, guild, site::Page::BonsPlans, &mut components);
    let known = settings.panel_message_id.as_deref().and_then(parse_id);
    if let Some(message_id) = messages::upsert(ctx, channel_id, known, &Outgoing::components_v2(components)).await? {
        config::set_panel_message(&ctx.db, guild, &message_id.to_string()).await?;
    }
    Ok(())
}
