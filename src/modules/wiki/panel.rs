//! Panneau permanent « Matériel par braquage » : publié dans le salon réglé
//! (`/config wiki`), édité en place quand les données du wiki changent,
//! republié s'il a disparu. Les menus « Détail d'un bâtiment » et « Détail
//! d'un braquage ou événement » renvoient la fiche complète en éphémère.
//! Jamais dans un salon que @everyone peut voir.

use super::{board, config, service};
use crate::{
    context::{Context, Ctx},
    discord::{
        messages::{self, Outgoing, parse_id},
        rights,
    },
    modules::stats::{config::Blocker, panel::everyone_sees},
};
use anyhow::Result;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};
use twilight_model::id::{
    Id,
    marker::{ChannelMarker, GuildMarker},
};

/// Dernier rendu publié par serveur depuis le démarrage : un panneau inchangé
/// n'est pas réédité.
static SEEN: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Mutex::default);
/// Un verrou par serveur : publication, réglage et retrait ne se croisent pas.
static LOCKS: LazyLock<Mutex<HashMap<String, Arc<AsyncMutex<()>>>>> = LazyLock::new(Mutex::default);

fn seen(guild: &str) -> Option<String> {
    SEEN.lock().ok().and_then(|seen| seen.get(guild).cloned())
}

fn remember(guild: &str, rendered: Option<String>) {
    if let Ok(mut seen) = SEEN.lock() {
        match rendered {
            Some(rendered) => seen.insert(guild.to_owned(), rendered),
            None => seen.remove(guild),
        };
    }
}

/// Verrou du panneau d'un serveur.
pub async fn lock(guild: &str) -> OwnedMutexGuard<()> {
    let lock = match LOCKS.lock() {
        Ok(mut locks) => Arc::clone(locks.entry(guild.to_owned()).or_default()),
        Err(_) => Arc::new(AsyncMutex::new(())),
    };
    lock.lock_owned().await
}

/// Droits qui manquent au bot pour publier (ou, `known`, éditer) le panneau.
pub fn rights_problem(ctx: &Ctx, channel_id: Id<ChannelMarker>, known: bool) -> Option<rights::Problem> {
    let needed = if known { rights::UPDATE_EMBED } else { rights::POST_EMBED };
    rights::check(ctx, config::WHAT, &channel_id.to_string(), needed, known)
}

/// Ce qui empêche le panneau d'être publié dans ce salon, d'après le cache.
pub fn blocker(ctx: &Ctx, guild_id: Id<GuildMarker>, channel_id: Id<ChannelMarker>, known: bool) -> Option<Blocker> {
    config::blocker(rights_problem(ctx, channel_id, known), everyone_sees(ctx, guild_id, channel_id))
}

/// Issue d'une publication.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Published {
    Posted,
    Unchanged,
    NoPanel,
    Blocked(Blocker),
}

/// Publie le panneau d'un serveur, sous son verrou.
pub async fn publish(ctx: &Ctx, guild: &str, force: bool) -> Result<Published> {
    let _guard = lock(guild).await;
    publish_locked(ctx, guild, force).await
}

/// Publie le panneau dans son salon (édité, ou republié s'il a disparu) s'il
/// a changé depuis le dernier rendu, ou si c'est forcé. Le verrou doit être tenu.
pub async fn publish_locked(ctx: &Ctx, guild: &str, force: bool) -> Result<Published> {
    let settings = config::get(&ctx.db, guild).await?;
    let (Some(guild_id), Some(channel_id)) =
        (parse_id::<GuildMarker>(guild), settings.channel_id.as_deref().and_then(parse_id::<ChannelMarker>))
    else {
        remember(guild, None);
        return Ok(Published::NoPanel);
    };
    let known = settings.panel_message_id.as_deref().and_then(parse_id);
    if let Some(problem) = blocker(ctx, guild_id, channel_id, known.is_some()) {
        // Salon devenu visible de tous : le panneau déjà publié s'en va.
        if let Some(message_id) = known.filter(|_| problem == Blocker::Public) {
            messages::delete_quietly(ctx, channel_id, message_id).await;
            config::clear_panel_message(&ctx.db, guild).await?;
            remember(guild, None);
        }
        return Ok(Published::Blocked(problem));
    }
    let targets = service::targets(&ctx.db).await?;
    let updated = service::sync_state(&ctx.db).await?.last_index_at;
    // Components V2 : un ancien panneau en embeds est édité avec le drapeau,
    // ou republié (et l'ancien supprimé) si Discord refuse la conversion.
    let message = Outgoing::components_v2(board::panel(&targets, updated));
    let rendered = serde_json::to_string(&(&message.embeds, &message.components))?;
    if !crate::modules::stats::panel::should_publish(force, known.is_some(), seen(guild).as_deref(), &rendered) {
        return Ok(Published::Unchanged);
    }
    if let Some(message_id) = messages::upsert(ctx, channel_id, known, &message).await? {
        // Le salon a changé entre-temps : ce message n'est plus le panneau.
        if !config::set_panel_message(&ctx.db, guild, &channel_id.to_string(), &message_id.to_string()).await? {
            messages::delete_quietly(ctx, channel_id, message_id).await;
            return Ok(Published::NoPanel);
        }
    }
    remember(guild, Some(rendered));
    Ok(Published::Posted)
}

/// Retire le panneau publié (`/config wiki arreter:true`, changement de salon).
pub async fn remove(ctx: &Ctx, guild: &str, channel: &str, message: &str) {
    if let (Some(channel_id), Some(message_id)) = (parse_id(channel), parse_id(message)) {
        messages::delete_quietly(ctx, channel_id, message_id).await;
    }
    remember(guild, None);
}

/// Met à jour les panneaux de tous les serveurs, en traçant les erreurs.
pub async fn publish_all(ctx: &Context, force: bool) {
    let guilds = match config::guilds_with_panel(&ctx.db).await {
        Ok(guilds) => guilds,
        Err(error) => return tracing::error!(?error, "lecture des panneaux du wiki"),
    };
    for guild in guilds {
        match publish(ctx, &guild, force).await {
            Ok(Published::Blocked(problem)) => {
                tracing::debug!(%guild, problem = %problem.short(), "panneau du wiki : publication impossible")
            }
            Ok(_) => {}
            Err(error) => tracing::warn!(%guild, ?error, "panneau du wiki : mise à jour impossible"),
        }
    }
}
