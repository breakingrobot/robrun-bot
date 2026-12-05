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
    modules::{
        notifications::{self, Kind, Plan, send::Notice},
        permissions,
    },
};
use anyhow::Result;
use twilight_model::id::marker::{ChannelMarker, GuildMarker, UserMarker};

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
/// message privé. Seul un membre du clan est prévenu : rôle membre perdu depuis
/// le lancement (ou rôles illisibles), rien ne part. Messages privés fermés ou
/// erreur Discord : tracé, sans relance. Renvoie qui a été prévenu.
pub async fn notify_due(ctx: &Ctx, timer: &Timer) -> Plan {
    let (Some(guild_id), Some(user_id)) =
        (parse_id::<GuildMarker>(&timer.guild_id), parse_id::<UserMarker>(&timer.user_id))
    else {
        return Plan::default();
    };
    match permissions::in_group(ctx, guild_id, user_id).await {
        Ok(true) => {}
        Ok(false) => {
            tracing::debug!(%user_id, "minuteur : propriétaire hors du clan, pas de message privé");
            return Plan::default();
        }
        Err(error) => {
            tracing::warn!(%user_id, ?error, "minuteur : rôles du propriétaire illisibles, pas de message privé");
            return Plan::default();
        }
    }
    let guild_name = ctx.cache.guild(guild_id).map(|g| g.name().to_owned());
    let message = Outgoing::components_v2(views::due_message(timer, guild_name.as_deref()));
    let owner = std::slice::from_ref(&timer.user_id);
    let notice = Notice::dm_only(message);
    match notifications::send::deliver(ctx, &timer.guild_id, Kind::ProductionTimer, owner, &notice).await {
        Ok(plan) => plan,
        Err(error) => {
            tracing::warn!(user_id = %timer.user_id, ?error, "minuteur : notification impossible");
            Plan::default()
        }
    }
}
