//! Publication de la recherche de mates sur Discord : message de chaque
//! recherche, panneau du salon, appels, vocal de groupe. Les erreurs Discord
//! sont tracées sans faire échouer l'action qui a précédé.

use super::{
    config,
    service::{self, Search},
    to_move,
    views::{self, Listed},
};
use crate::{
    context::Ctx,
    discord::{
        messages::{self, Mentions, Outgoing, is_not_found, parse_id},
        site,
    },
    events::Topic,
    modules::{
        notifications::{self, Kind, send::Notice},
        permissions::service as permissions,
        steam, vocaux,
    },
};
use anyhow::Result;
use std::collections::HashSet;
use twilight_model::{
    channel::message::Component,
    id::{
        Id,
        marker::{ChannelMarker, GuildMarker, UserMarker},
    },
};

/// Message complet d'une recherche, bouton « Ouvrir sur le site » compris.
pub async fn render(ctx: &Ctx, search: &Search) -> Result<Vec<Component>> {
    let members = service::members(&ctx.db, &search.guild_id, &search.id).await?;
    let mut components = views::search_message(search, &members);
    site::attach_page(ctx, &search.guild_id, site::Page::Mates, &mut components);
    Ok(components)
}

async fn channel(ctx: &Ctx, guild: &str) -> Result<Option<Id<ChannelMarker>>> {
    Ok(config::get(&ctx.db, guild).await?.channel_id.as_deref().and_then(parse_id))
}

/// Publie une recherche toute neuve dans le salon. `false` sans salon réglé.
pub async fn publish_new(ctx: &Ctx, search: &Search) -> Result<bool> {
    let Some(channel_id) = channel(ctx, &search.guild_id).await? else { return Ok(false) };
    let message = messages::send(ctx, channel_id, &Outgoing::components_v2(render(ctx, search).await?)).await?;
    service::set_message(&ctx.db, &search.guild_id, &search.id, &message.id.to_string()).await?;
    Ok(true)
}

/// Lien vers le message d'une recherche publiée.
pub fn link(channel: Option<&str>, search: &Search) -> Option<String> {
    match (channel, &search.message_id) {
        (Some(channel), Some(message)) => {
            Some(format!("https://discord.com/channels/{}/{channel}/{message}", search.guild_id))
        }
        _ => None,
    }
}

/// Type d'envoi aux personnes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeKind<'a> {
    /// Nouvelle recherche pour une activité suivie ; `dm` : le message privé
    /// de qui préfère être prévenu ainsi.
    NewSearch { dm: &'a str },
    /// Le groupe de la personne est complet.
    GroupFormed,
}

impl NoticeKind<'_> {
    /// Type de notification personnelle dont l'envoi suit le réglage de chacun.
    /// L'appel du groupe formé n'en est pas un : il répond au geste de la
    /// personne (elle a pris une place), elle est toujours mentionnée.
    pub fn personal(self) -> Option<Kind> {
        match self {
            Self::NewSearch { .. } => Some(Kind::MatesSearch),
            Self::GroupFormed => None,
        }
    }
}

/// Point unique de tout envoi aux personnes (abonnés, groupe formé) : seuls
/// les membres du clan sont appelés. Les abonnés sont prévenus selon leurs
/// notifications personnelles (type « mates » : message privé, mention dans le
/// salon des recherches, ou rien ; sans salon réglé, la mention devient un
/// message privé). Le groupe formé est mentionné dans le salon ; sans salon, rien.
pub async fn notify(
    ctx: &Ctx,
    guild: &str,
    kind: NoticeKind<'_>,
    users: &[String],
    text: impl Fn(&[String]) -> String + Sync,
) {
    if let Err(error) = try_notify(ctx, guild, kind, users, text).await {
        tracing::warn!(%guild, ?kind, ?error, "recherche de mates : appel impossible");
    }
}

async fn try_notify(
    ctx: &Ctx,
    guild: &str,
    kind: NoticeKind<'_>,
    users: &[String],
    text: impl Fn(&[String]) -> String + Sync,
) -> Result<()> {
    let Some(guild_id) = parse_id::<GuildMarker>(guild) else { return Ok(()) };
    let channel_id = channel(ctx, guild).await?;
    let roles = permissions::roles(&ctx.db, guild).await?;
    // Seuls les membres du clan sont appelés, et nommés dans le texte.
    let users: Vec<String> = users
        .iter()
        .filter(|user| {
            parse_id::<UserMarker>(user).and_then(|id| ctx.cache.member(guild_id, id)).is_some_and(|member| {
                let held: Vec<String> = member.roles().iter().map(ToString::to_string).collect();
                roles.in_group(&held)
            })
        })
        .cloned()
        .collect();
    if let (Some(personal), NoticeKind::NewSearch { dm }) = (kind.personal(), kind) {
        let notice = Notice { dm: Outgoing::text(dm), channel: channel_id, mention: &text };
        notifications::send::deliver(ctx, guild, personal, &users, &notice).await?;
        return Ok(());
    }
    let Some(channel_id) = channel_id else { return Ok(()) };
    for batch in users.chunks(views::MENTION_BATCH) {
        let ids: Vec<Id<UserMarker>> = batch.iter().filter_map(|user| parse_id(user)).collect();
        let mentions = Mentions::Explicit { users: ids, roles: Vec::new(), everyone: false };
        messages::send(ctx, channel_id, &Outgoing::text(text(batch)).with_mentions(mentions)).await?;
    }
    Ok(())
}

/// Remet à jour le message d'une recherche, le panneau et le site.
pub async fn refresh(ctx: &Ctx, guild: &str, search_id: &str) {
    if let Err(error) = try_refresh_search(ctx, guild, search_id).await {
        tracing::warn!(%guild, %search_id, ?error, "message de recherche de mates : mise à jour impossible");
    }
    refresh_panel(ctx, guild).await;
}

async fn try_refresh_search(ctx: &Ctx, guild: &str, search_id: &str) -> Result<()> {
    let Some(search) = service::get(&ctx.db, guild, search_id).await? else { return Ok(()) };
    let (Some(channel_id), Some(message_id)) =
        (channel(ctx, guild).await?, search.message_id.as_deref().and_then(parse_id))
    else {
        return Ok(());
    };
    let outgoing = Outgoing::components_v2(render(ctx, &search).await?);
    match messages::edit(ctx, channel_id, message_id, &outgoing).await {
        Ok(_) => Ok(()),
        // Message supprimé à la main : la recherche reste sur le panneau et le site.
        Err(error) if error.downcast_ref::<twilight_http::Error>().is_some_and(is_not_found) => Ok(()),
        Err(error) => Err(error),
    }
}

/// Après un départ du serveur : toutes les recherches du tableau (places
/// libérées, recherches closes avec leur lanceur), le panneau et le site.
pub async fn refresh_all(ctx: &Ctx, guild: &str) {
    let since = crate::util::time::DbTime(crate::util::time::DbTime::now().0 - jiff::SignedDuration::from_mins(5));
    let touched = async {
        let mut ids: Vec<String> = service::active(&ctx.db, guild).await?.into_iter().map(|s| s.id).collect();
        // Closes à l'instant avec leur lanceur : leur message perd ses boutons.
        ids.extend(
            service::history(&ctx.db, guild, 20)
                .await?
                .into_iter()
                .filter(|s| s.closed_at.is_some_and(|at| at.0 > since.0))
                .map(|s| s.id),
        );
        anyhow::Ok(ids)
    };
    match touched.await {
        Ok(ids) => {
            for id in ids {
                if let Err(error) = try_refresh_search(ctx, guild, &id).await {
                    tracing::warn!(%guild, search_id = %id, ?error, "message de recherche de mates : mise à jour impossible");
                }
            }
        }
        Err(error) => tracing::warn!(%guild, ?error, "recherche de mates : lecture impossible après un départ"),
    }
    refresh_panel(ctx, guild).await;
}

/// Met à jour le panneau du salon (republié s'il a disparu) et le site.
pub async fn refresh_panel(ctx: &Ctx, guild: &str) {
    ctx.events.publish(guild, Topic::Mates);
    if let Err(error) = try_refresh_panel(ctx, guild).await {
        tracing::warn!(%guild, ?error, "panneau de recherche de mates : mise à jour impossible");
    }
}

async fn try_refresh_panel(ctx: &Ctx, guild: &str) -> Result<()> {
    let settings = config::get(&ctx.db, guild).await?;
    let Some(channel_id) = settings.channel_id.as_deref().and_then(parse_id::<ChannelMarker>) else {
        return Ok(());
    };
    let searches = service::active(&ctx.db, guild).await?;
    let mut counts = Vec::with_capacity(searches.len());
    for search in &searches {
        counts.push(service::members(&ctx.db, guild, &search.id).await?.len());
    }
    let listed: Vec<Listed<'_>> = searches
        .iter()
        .zip(counts)
        .map(|(search, members)| Listed { search, members, link: link(settings.channel_id.as_deref(), search) })
        .collect();
    let mut components = views::panel(&listed);
    site::attach_page(ctx, guild, site::Page::Mates, &mut components);
    let known = settings.panel_message_id.as_deref().and_then(parse_id);
    if let Some(message_id) = messages::upsert(ctx, channel_id, known, &Outgoing::components_v2(components)).await? {
        config::set_panel_message(&ctx.db, guild, &message_id.to_string()).await?;
    }
    Ok(())
}

/// Ouvre le vocal du groupe formé (mécanisme unique des vocaux temporaires)
/// et y déplace les membres déjà en vocal. `None` sans catégorie réglée ou
/// si personne du groupe n'est en vocal.
pub async fn open_voice(ctx: &Ctx, search: &Search, members: &[String]) -> Result<Option<String>> {
    let (Some(guild_id), Some(host)) = (parse_id::<GuildMarker>(&search.guild_id), parse_id(&search.host_id)) else {
        return Ok(None);
    };
    let in_voice: HashSet<String> = steam::in_voice(ctx, guild_id).into_keys().collect();
    let moving = to_move(members, &in_voice);
    if moving.is_empty() {
        return Ok(None);
    }
    let name = format!("🎮 {}", views::search_title(search));
    let Some(channel) = vocaux::open_temporary(ctx, guild_id, &name, host).await? else { return Ok(None) };
    for user in &moving {
        if let Some(user_id) = parse_id(user) {
            vocaux::move_to(ctx, guild_id, user_id, channel).await;
        }
    }
    Ok(Some(channel.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_subscriber_calls_follow_the_personal_notification_settings() {
        // Appel des abonnés : le réglage « mates » de chacun (message privé, mention, rien).
        assert_eq!(NoticeKind::NewSearch { dm: "" }.personal(), Some(Kind::MatesSearch));
        // Groupe formé : réponse au geste de la personne (elle a pris la dernière place), toujours mentionnée.
        assert_eq!(NoticeKind::GroupFormed.personal(), None);
    }
}
