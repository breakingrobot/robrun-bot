//! Publication de l'alerte raid sur Discord : message de chaque alerte,
//! panneau du salon, appels, messages privés, vocal de défense. Les erreurs
//! Discord sont tracées sans faire échouer l'action qui a précédé.

use super::{
    config,
    service::{self, Alert},
    views::{self, AlertCard, Listed},
};
use crate::{
    context::Ctx,
    discord::{
        messages::{self, Mentions, Outgoing, is_not_found, parse_id},
        site,
    },
    events::Topic,
    util::format::truncate,
};
use anyhow::Result;
use twilight_model::{
    channel::{ChannelType, message::Component},
    id::{
        Id,
        marker::{ChannelMarker, GuildMarker, RoleMarker, UserMarker},
    },
};

/// Message complet d'une alerte, bouton « Ouvrir sur le site » compris.
pub async fn render(ctx: &Ctx, alert: &Alert) -> Result<Vec<Component>> {
    let responders = service::responders(&ctx.db, &alert.guild_id, &alert.id).await?;
    let mut components = views::alert_message(&AlertCard { alert, responders: &responders });
    site::attach_page(ctx, &alert.guild_id, site::Page::Raid, &mut components);
    Ok(components)
}

async fn channel(ctx: &Ctx, guild: &str) -> Result<Option<Id<ChannelMarker>>> {
    Ok(config::get(&ctx.db, guild).await?.channel_id.as_deref().and_then(parse_id))
}

/// Publie une alerte toute neuve dans le salon d'alerte. `false` sans salon réglé.
pub async fn publish_new(ctx: &Ctx, alert: &Alert) -> Result<bool> {
    let Some(channel_id) = channel(ctx, &alert.guild_id).await? else { return Ok(false) };
    let message = messages::send(ctx, channel_id, &Outgoing::components_v2(render(ctx, alert).await?)).await?;
    service::set_message(&ctx.db, &alert.guild_id, &alert.id, &message.id.to_string()).await?;
    Ok(true)
}

/// Lien vers le message d'une alerte publiée.
pub async fn link(ctx: &Ctx, alert: &Alert) -> Result<Option<String>> {
    let channel = config::get(&ctx.db, &alert.guild_id).await?.channel_id;
    Ok(match (channel, &alert.message_id) {
        (Some(channel), Some(message)) => {
            Some(format!("https://discord.com/channels/{}/{channel}/{message}", alert.guild_id))
        }
        _ => None,
    })
}

/// Remet à jour le message d'une alerte, le panneau et le site.
pub async fn refresh(ctx: &Ctx, guild: &str, alert_id: &str) {
    ctx.events.publish(guild, Topic::Raid);
    if let Err(error) = try_refresh_alert(ctx, guild, alert_id).await {
        tracing::warn!(%guild, %alert_id, ?error, "message d'alerte raid : mise à jour impossible");
    }
    refresh_panel(ctx, guild).await;
}

async fn try_refresh_alert(ctx: &Ctx, guild: &str, alert_id: &str) -> Result<()> {
    let Some(alert) = service::get(&ctx.db, guild, alert_id).await? else { return Ok(()) };
    let (Some(channel_id), Some(message_id)) =
        (channel(ctx, guild).await?, alert.message_id.as_deref().and_then(parse_id))
    else {
        return Ok(());
    };
    let outgoing = Outgoing::components_v2(render(ctx, &alert).await?);
    match messages::edit(ctx, channel_id, message_id, &outgoing).await {
        Ok(_) => Ok(()),
        // Message supprimé à la main : l'alerte reste sur le panneau et le site.
        Err(error) if error.downcast_ref::<twilight_http::Error>().is_some_and(is_not_found) => Ok(()),
        Err(error) => Err(error),
    }
}

/// Met à jour le panneau du salon d'alerte (republié s'il a disparu) et le site.
pub async fn refresh_panel(ctx: &Ctx, guild: &str) {
    ctx.events.publish(guild, Topic::Raid);
    if let Err(error) = try_refresh_panel(ctx, guild).await {
        tracing::warn!(%guild, ?error, "panneau d'alerte raid : mise à jour impossible");
    }
}

async fn try_refresh_panel(ctx: &Ctx, guild: &str) -> Result<()> {
    let settings = config::get(&ctx.db, guild).await?;
    let Some(channel_id) = settings.channel_id.as_deref().and_then(parse_id::<ChannelMarker>) else {
        return Ok(());
    };
    let bases = service::bases(&ctx.db, guild).await?;
    let alerts = service::open(&ctx.db, guild).await?;
    let mut counts = Vec::with_capacity(alerts.len());
    for alert in &alerts {
        counts.push(service::responders(&ctx.db, guild, &alert.id).await?.len());
    }
    let listed: Vec<Listed<'_>> = alerts
        .iter()
        .zip(counts)
        .map(|(alert, responders)| Listed {
            alert,
            responders,
            link: alert.message_id.as_deref().map(|m| format!("https://discord.com/channels/{guild}/{channel_id}/{m}")),
        })
        .collect();
    let mut components = views::panel(&bases, &listed);
    site::attach_page(ctx, guild, site::Page::Raid, &mut components);
    let known = settings.panel_message_id.as_deref().and_then(parse_id);
    if let Some(message_id) = messages::upsert(ctx, channel_id, known, &Outgoing::components_v2(components)).await? {
        config::set_panel_message(&ctx.db, guild, &message_id.to_string()).await?;
    }
    Ok(())
}

/// Message dans le salon d'alerte qui mentionne les personnes données.
pub async fn call_users(ctx: &Ctx, guild: &str, text: &str, users: &[String]) -> Result<()> {
    let Some(channel_id) = channel(ctx, guild).await? else { return Ok(()) };
    let users: Vec<Id<UserMarker>> = users.iter().filter_map(|u| parse_id(u)).collect();
    let mentions = Mentions::Explicit { users, roles: Vec::new(), everyone: false };
    messages::send(ctx, channel_id, &Outgoing::text(text).with_mentions(mentions)).await?;
    Ok(())
}

/// Message dans le salon d'alerte qui mentionne un rôle.
pub async fn call_role(ctx: &Ctx, guild: &str, text: &str, role: Id<RoleMarker>) -> Result<()> {
    let Some(channel_id) = channel(ctx, guild).await? else { return Ok(()) };
    let mentions = Mentions::Explicit { users: Vec::new(), roles: vec![role], everyone: false };
    messages::send(ctx, channel_id, &Outgoing::text(text).with_mentions(mentions)).await?;
    Ok(())
}

/// Message privé, sans bruit si la personne les refuse.
pub async fn dm(ctx: &Ctx, user: &str, text: &str) {
    let Some(user_id) = parse_id::<UserMarker>(user) else { return };
    let sent = async {
        let channel = ctx.http.create_private_channel(user_id).await?.model().await?;
        messages::send(ctx, channel.id, &Outgoing::text(text)).await
    };
    if let Err(error) = sent.await {
        tracing::debug!(%user_id, ?error, "alerte raid en message privé impossible");
    }
}

/// Membres du serveur qui portent un rôle, avec tous leurs rôles, d'après le cache.
pub fn role_holders(ctx: &Ctx, guild: Id<GuildMarker>, role: Id<RoleMarker>) -> Vec<(String, Vec<String>)> {
    let Some(ids) = ctx.cache.guild_members(guild) else { return Vec::new() };
    ids.iter()
        .filter_map(|user| {
            let member = ctx.cache.member(guild, *user)?;
            member
                .roles()
                .contains(&role)
                .then(|| (user.to_string(), member.roles().iter().map(ToString::to_string).collect()))
        })
        .collect()
}

/// Crée le vocal de défense dans la catégorie réglée ; `None` sans catégorie.
pub async fn open_voice(ctx: &Ctx, alert: &Alert) -> Result<Option<String>> {
    let settings = config::get(&ctx.db, &alert.guild_id).await?;
    let (Some(guild_id), Some(category)) =
        (parse_id(&alert.guild_id), settings.voice_category_id.as_deref().and_then(parse_id::<ChannelMarker>))
    else {
        return Ok(None);
    };
    let name = truncate(&format!("🛡️ Défense {}", alert.team_name), 100);
    let channel =
        ctx.http.create_guild_channel(guild_id, &name).kind(ChannelType::GuildVoice).parent_id(category).await?;
    Ok(Some(channel.model().await?.id.to_string()))
}

/// Supprime le vocal de défense ; un salon déjà disparu compte comme supprimé.
pub async fn drop_voice(ctx: &Ctx, channel: &str) -> bool {
    let Some(channel_id) = parse_id::<ChannelMarker>(channel) else { return true };
    match ctx.http.delete_channel(channel_id).await {
        Ok(_) => true,
        Err(error) if is_not_found(&error) => true,
        Err(error) => {
            tracing::warn!(%channel_id, %error, "vocal de défense : suppression impossible");
            false
        }
    }
}
