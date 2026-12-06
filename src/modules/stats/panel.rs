//! Panneau permanent des classements : publié dans le salon réglé
//! (`/config stats`), édité en place, republié s'il a disparu. Une tâche de
//! fond le tient à jour : sur demande après ce qui change les chiffres (op ou
//! alerte close, déclaration, cycle ouvert ou clos, départ du serveur) et
//! toutes les 10 minutes pour le temps de jeu et les rôles. Il n'est réédité
//! que si son rendu a changé : l'API Discord n'est pas sollicitée pour rien.
//!
//! Le panneau est visible de tous ceux qui voient le salon : il n'est jamais
//! publié dans un salon que @everyone peut voir.

use super::{
    Category,
    config::{self, Blocker},
    default_cycle, last_closed, rank,
    service::{self, Period},
    views::{self, AWARD_NAMES, Board},
};
use crate::{
    context::{Context, Ctx},
    discord::{
        messages::{self, Outgoing, parse_id},
        rights, site,
    },
    util::time::DbTime,
};
use anyhow::Result;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;
use tokio::sync::{Mutex as AsyncMutex, Notify, OwnedMutexGuard};
use twilight_model::{
    channel::permission_overwrite::PermissionOverwriteType,
    guild::Permissions,
    id::{
        Id,
        marker::{ChannelMarker, GuildMarker, RoleMarker},
    },
};

/// Cycles lus pour choisir celui montré et le dernier clos.
const CYCLES_READ: i64 = 10;
/// Passage périodique : le temps de jeu avance sans événement.
const INTERVAL: Duration = Duration::from_secs(10 * 60);
/// Un passage sur six (toutes les heures) réédite même sans changement, pour
/// republier un panneau supprimé à la main.
const FORCE_EVERY: u32 = 6;
/// Attente après une demande : les événements rapprochés ne font qu'une mise à jour.
const DEBOUNCE: Duration = Duration::from_secs(2);

/// Dernier rendu publié par serveur depuis le démarrage : un panneau inchangé
/// n'est pas réédité ; le premier rendu après un redémarrage l'est toujours.
static SEEN: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Mutex::default);
/// Un verrou par serveur : publication, réglage et retrait ne se croisent pas
/// (pas de panneau en double, pas de panneau qui revient après `arreter`).
static LOCKS: LazyLock<Mutex<HashMap<String, Arc<AsyncMutex<()>>>>> = LazyLock::new(Mutex::default);
/// Serveurs dont le panneau est à mettre à jour, et le réveil de la tâche.
static REQUESTED: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);
static WAKE: LazyLock<Notify> = LazyLock::new(Notify::new);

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

/// Verrou du panneau d'un serveur, tenu pendant une publication ou un réglage.
pub async fn lock(guild: &str) -> OwnedMutexGuard<()> {
    let lock = match LOCKS.lock() {
        Ok(mut locks) => Arc::clone(locks.entry(guild.to_owned()).or_default()),
        Err(_) => Arc::new(AsyncMutex::new(())),
    };
    lock.lock_owned().await
}

/// Demande une mise à jour du panneau, faite en tâche de fond : rien à
/// attendre ni à calculer pour l'action qui l'appelle.
pub fn request(guild: &str) {
    if let Ok(mut requested) = REQUESTED.lock() {
        requested.insert(guild.to_owned());
    }
    WAKE.notify_one();
}

/// Serveurs demandés depuis le dernier appel.
fn take_requested() -> Vec<String> {
    REQUESTED.lock().map(|mut requested| requested.drain().collect()).unwrap_or_default()
}

/// Faut-il (ré)éditer le panneau ? Toujours sans message connu ou quand c'est
/// forcé, sinon seulement si le rendu diffère du dernier publié.
pub fn should_publish(force: bool, known: bool, seen: Option<&str>, rendered: &str) -> bool {
    force || !known || seen != Some(rendered)
}

/// Les membres du serveur sont-ils chargés dans le cache (95 % au moins du
/// compte annoncé par Discord, pour tolérer un léger écart) ? Avant
/// (démarrage), le clan paraîtrait vide et le panneau aussi.
pub fn members_loaded(cached: usize, expected: Option<u64>) -> bool {
    expected.is_some_and(|expected| expected > 0 && cached as u64 * 100 >= expected * 95)
}

/// @everyone voit-il ce salon ? Permissions de @everyone sur le serveur, puis
/// sa dérogation dans le salon. Un salon absent du cache est tenu pour privé
/// (le bot ne peut de toute façon pas y publier).
pub fn everyone_sees(ctx: &Ctx, guild_id: Id<GuildMarker>, channel_id: Id<ChannelMarker>) -> bool {
    let Some(channel) = ctx.cache.channel(channel_id) else { return false };
    let everyone: Id<RoleMarker> = guild_id.cast();
    let base = ctx.cache.role(everyone).map_or(Permissions::empty(), |role| role.permissions);
    let overwrite = channel.permission_overwrites.as_ref().and_then(|overwrites| {
        overwrites.iter().find_map(|o| {
            (o.kind == PermissionOverwriteType::Role && o.id == everyone.cast()).then_some((o.allow, o.deny))
        })
    });
    crate::modules::steam::clan_sees(base, overwrite, None)
}

/// Droits qui manquent au bot pour publier le panneau dans ce salon (`known` :
/// le mettre à jour, Discord ne demande alors pas d'y écrire), d'après le cache.
pub fn rights_problem(ctx: &Ctx, channel_id: Id<ChannelMarker>, known: bool) -> Option<rights::Problem> {
    let needed = if known { rights::UPDATE_EMBED } else { rights::POST_EMBED };
    rights::check(ctx, config::WHAT, &channel_id.to_string(), needed, known)
}

/// Ce qui empêche le panneau d'être publié dans ce salon (droit du bot
/// manquant, salon visible de tous), d'après le cache.
pub fn blocker(ctx: &Ctx, guild_id: Id<GuildMarker>, channel_id: Id<ChannelMarker>, known: bool) -> Option<Blocker> {
    config::blocker(rights_problem(ctx, channel_id, known), everyone_sees(ctx, guild_id, channel_id))
}

/// Classements montrés : cycle par défaut (en cours, sinon le dernier clos)
/// avec les distinctions du dernier cycle clos, ou tous les temps. Membres
/// actuels du clan seulement, comptes Steam masqués exclus (comme `/stats`).
pub async fn board(ctx: &Ctx, guild_id: Id<GuildMarker>, all_time: bool, now: DbTime) -> Result<Board> {
    let (db, guild) = (&ctx.db, guild_id.to_string());
    let cycles = service::cycles(db, &guild, CYCLES_READ).await?;
    let cycle = if all_time { None } else { default_cycle(&cycles) };
    let period = cycle.map_or_else(|| Period::all_time(now), |cycle| Period::cycle(cycle, now));
    let figures = service::figures(db, &guild, &period).await?;
    let members = service::clan_of(ctx, guild_id).await?;
    let boards = Category::ALL.into_iter().map(|category| (category, rank(&figures, &members, category))).collect();
    let collective = service::collective(db, &guild, &period).await?;
    // Le bilan du cycle clos, réutilisé : mêmes distinctions, membres actuels.
    let previous = match cycle.and(last_closed(&cycles)) {
        Some(closed) => {
            let awards = service::awards_of(db, &guild, closed, &members, now).await?;
            Some((service::period_label(Some(closed)), awards.iter().map(|a| a.summary(AWARD_NAMES)).collect()))
        }
        None => None,
    };
    Ok(Board {
        period: service::period_label(cycle),
        all_time: cycle.is_none(),
        running: cycles.iter().any(|cycle| cycle.closed_at.is_none()),
        boards,
        collective,
        previous,
    })
}

/// Issue d'une publication.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Published {
    /// Panneau publié ou réédité.
    Posted,
    /// Rendu identique au dernier publié : rien envoyé.
    Unchanged,
    /// Pas de salon réglé.
    NoPanel,
    /// Membres du serveur pas encore chargés (démarrage) : rien envoyé.
    NotReady,
    /// Le panneau ne peut pas être publié dans ce salon (droit, visibilité).
    Blocked(Blocker),
}

/// [`publish_locked`] sous le verrou du serveur.
pub async fn publish(ctx: &Ctx, guild: &str, force: bool) -> Result<Published> {
    let _guard = lock(guild).await;
    publish_locked(ctx, guild, force).await
}

/// Publie le panneau dans son salon (édité, ou republié s'il a disparu) si
/// [`should_publish`]. Le verrou du serveur doit être tenu.
pub async fn publish_locked(ctx: &Ctx, guild: &str, force: bool) -> Result<Published> {
    let settings = config::get(&ctx.db, guild).await?;
    let (Some(guild_id), Some(channel_id)) =
        (parse_id::<GuildMarker>(guild), settings.channel_id.as_deref().and_then(parse_id::<ChannelMarker>))
    else {
        remember(guild, None);
        return Ok(Published::NoPanel);
    };
    let cached = ctx.cache.guild_members(guild_id).map_or(0, |members| members.len());
    if !members_loaded(cached, ctx.cache.guild(guild_id).and_then(|g| g.member_count())) {
        return Ok(Published::NotReady);
    }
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
    let shown = board(ctx, guild_id, false, DbTime::now()).await?;
    let components = views::panel(&shown, site::button(ctx, guild_id, site::Page::Classements));
    let rendered = serde_json::to_string(&components)?;
    if !should_publish(force, known.is_some(), seen(guild).as_deref(), &rendered) {
        return Ok(Published::Unchanged);
    }
    if let Some(message_id) = messages::upsert(ctx, channel_id, known, &Outgoing::components_v2(components)).await? {
        let channel = channel_id.to_string();
        // Le salon a changé entre-temps (réglage hors verrou) : ce message n'est plus le panneau.
        if !config::set_panel_message(&ctx.db, guild, &channel, &message_id.to_string()).await? {
            messages::delete_quietly(ctx, channel_id, message_id).await;
            return Ok(Published::NoPanel);
        }
    }
    remember(guild, Some(rendered));
    Ok(Published::Posted)
}

/// Retire le panneau publié (`/config stats arreter:true`, changement de salon).
pub async fn remove(ctx: &Ctx, guild: &str, channel: &str, message: &str) {
    if let (Some(channel_id), Some(message_id)) = (parse_id(channel), parse_id(message)) {
        messages::delete_quietly(ctx, channel_id, message_id).await;
    }
    remember(guild, None);
}

/// Publie les serveurs donnés en traçant les erreurs.
async fn publish_all(ctx: &Ctx, guilds: Vec<String>, force: bool) {
    for guild in guilds {
        match publish(ctx, &guild, force).await {
            Ok(Published::Blocked(problem)) => {
                tracing::debug!(%guild, problem = %problem.short(), "panneau des classements : publication impossible")
            }
            Ok(_) => {}
            Err(error) => tracing::warn!(%guild, ?error, "panneau des classements : mise à jour impossible"),
        }
    }
}

/// Lance la tâche du panneau : les demandes (regroupées), et un passage
/// toutes les 10 minutes sur tous les serveurs qui ont un panneau.
pub fn spawn(ctx: Context) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut passes: u32 = 0;
        loop {
            tokio::select! {
                _ = ticker.tick() => {
                    let force = passes.is_multiple_of(FORCE_EVERY);
                    passes = passes.wrapping_add(1);
                    match config::guilds_with_panel(&ctx.db).await {
                        Ok(guilds) => publish_all(&ctx, guilds, force).await,
                        Err(error) => tracing::error!(?error, "lecture des panneaux des classements"),
                    }
                }
                () = WAKE.notified() => {
                    tokio::time::sleep(DEBOUNCE).await;
                    publish_all(&ctx, take_requested(), false).await;
                }
            }
        }
    });
    tracing::info!("tâche des classements démarrée (panneau sur demande et toutes les 10 minutes)");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_is_edited_only_when_it_changed_unless_forced() {
        assert!(should_publish(false, false, Some("a"), "a"), "message inconnu : publié");
        assert!(should_publish(false, true, None, "a"), "premier rendu depuis le démarrage");
        assert!(should_publish(false, true, Some("a"), "b"), "contenu changé");
        assert!(!should_publish(false, true, Some("a"), "a"), "inchangé : rien n'est envoyé");
        assert!(should_publish(true, true, Some("a"), "a"), "forcé (republication horaire)");
    }

    #[test]
    fn nothing_is_published_before_the_members_are_loaded() {
        assert!(!members_loaded(0, None), "serveur pas encore reçu");
        assert!(!members_loaded(1, Some(250)), "membres en cours de chargement");
        assert!(!members_loaded(237, Some(250)), "moins de 95 %");
        assert!(members_loaded(238, Some(250)), "léger écart toléré");
        assert!(members_loaded(250, Some(250)));
        assert!(!members_loaded(0, Some(0)));
    }

    #[test]
    fn requests_are_grouped_until_the_task_takes_them() {
        request("g-demande");
        request("g-demande");
        let taken = take_requested();
        assert_eq!(taken.iter().filter(|g| *g == "g-demande").count(), 1, "une seule mise à jour");
        assert!(!take_requested().contains(&"g-demande".to_owned()));
    }
}
