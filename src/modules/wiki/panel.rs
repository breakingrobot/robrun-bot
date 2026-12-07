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
use twilight_model::{
    channel::message::MessageFlags,
    guild::Permissions,
    id::{
        Id,
        marker::{ChannelMarker, GuildMarker},
    },
};

/// Dernier rendu publié par serveur depuis le démarrage : un panneau inchangé
/// n'est pas réédité.
static SEEN: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Mutex::default);
/// Panneau connu en Components V2, par serveur (identifiant du message) :
/// publié ou lu ainsi depuis le démarrage.
static V2: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Mutex::default);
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

/// Panneau déjà publié, d'après ce qu'en sait le bot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stored {
    /// Aucun : il faut le publier.
    None,
    /// Publié, mais pas (encore) su en Components V2 : un ancien panneau à
    /// embeds dont la conversion peut demander de le republier.
    NotYetV2,
    /// Publié en Components V2 : une édition suffit.
    V2,
}

fn remember_v2(guild: &str, message: &str) {
    if let Ok(mut v2) = V2.lock() {
        v2.insert(guild.to_owned(), message.to_owned());
    }
}

/// État du panneau `message` d'un serveur.
pub fn stored(guild: &str, message: Option<&str>) -> Stored {
    let Some(message) = message else { return Stored::None };
    let v2 = V2.lock().ok().is_some_and(|v2| v2.get(guild).is_some_and(|known| known == message));
    if v2 { Stored::V2 } else { Stored::NotYetV2 }
}

/// Droits nécessaires : éditer un panneau V2, sinon pouvoir (re)publier.
fn needed(stored: Stored) -> Permissions {
    match stored {
        Stored::V2 => rights::UPDATE_EMBED,
        Stored::None | Stored::NotYetV2 => rights::POST_EMBED,
    }
}

/// Droits qui manquent au bot pour publier ou tenir à jour le panneau.
pub fn rights_problem(ctx: &Ctx, channel_id: Id<ChannelMarker>, stored: Stored) -> Option<rights::Problem> {
    rights::check(ctx, config::WHAT, &channel_id.to_string(), needed(stored), stored != Stored::None)
}

/// Ce qui empêche le panneau d'être publié dans ce salon, d'après le cache.
pub fn blocker(ctx: &Ctx, guild_id: Id<GuildMarker>, channel_id: Id<ChannelMarker>, stored: Stored) -> Option<Blocker> {
    config::blocker(rights_problem(ctx, channel_id, stored), everyone_sees(ctx, guild_id, channel_id))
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
    let mut state = stored(guild, settings.panel_message_id.as_deref());
    // Pas encore su en V2 (démarrage) : le message le dit lui-même.
    if let (Stored::NotYetV2, Some(message_id)) = (state, known)
        && messages::flags(ctx, channel_id, message_id)
            .await
            .is_some_and(|flags| flags.contains(MessageFlags::IS_COMPONENTS_V2))
    {
        remember_v2(guild, &message_id.to_string());
        state = Stored::V2;
    }
    if let Some(problem) = blocker(ctx, guild_id, channel_id, state) {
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
    let published = match messages::upsert(ctx, channel_id, known, &message).await? {
        Some(message_id) => {
            // Le salon a changé entre-temps : ce message n'est plus le panneau.
            if !config::set_panel_message(&ctx.db, guild, &channel_id.to_string(), &message_id.to_string()).await? {
                messages::delete_quietly(ctx, channel_id, message_id).await;
                return Ok(Published::NoPanel);
            }
            Some(message_id)
        }
        None => known,
    };
    if let Some(message_id) = published {
        remember_v2(guild, &message_id.to_string());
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

#[cfg(test)]
mod tests {
    use super::*;

    // Relecture #31, point 4 : un panneau pas encore en Components V2 peut
    // devoir être republié ; il faut alors aussi pouvoir écrire dans le salon.
    #[test]
    fn a_panel_not_yet_in_components_v2_also_needs_to_post() {
        assert_eq!(needed(Stored::None), rights::POST_EMBED);
        assert_eq!(needed(Stored::NotYetV2), rights::POST_EMBED);
        assert_eq!(needed(Stored::V2), rights::UPDATE_EMBED);
        remember_v2("1", "10");
        assert_eq!(stored("1", Some("10")), Stored::V2);
        assert_eq!(stored("1", Some("11")), Stored::NotYetV2, "autre message : rien de su");
        assert_eq!(stored("2", Some("10")), Stored::NotYetV2);
        assert_eq!(stored("1", None), Stored::None);
    }
}
