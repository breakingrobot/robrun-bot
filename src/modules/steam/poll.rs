//! Relève Steam : chaque minute, l'état de chaque membre lié est demandé à
//! Steam, enregistré (présence, sessions de jeu), et les messages privés qui
//! en découlent partent (profil privé, coéquipier en jeu). Le panneau « Qui est
//! en jeu » suit. À côté, le temps de jeu total de chaque membre du clan est
//! relevé une fois par jour, étalé sur la journée. Une erreur réseau ne fait
//! jamais tomber la tâche.

use super::{
    State, api,
    decide::{self, PrivateNotice},
    dm, panel, playtime, profile_url, service, store, welcome,
};
use crate::{
    context::Context,
    context::Ctx,
    discord::messages::parse_id,
    modules::notifications::{
        Kind,
        send::{self, Notice},
    },
    util::time::DbTime,
};
use anyhow::Result;
use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};
use twilight_model::id::{
    Id,
    marker::{GuildMarker, UserMarker},
};

const POLL_EVERY: Duration = Duration::from_secs(60);
/// Relances d'accueil : un passage toutes les 10 minutes suffit.
const WELCOME_EVERY: Duration = Duration::from_secs(600);
/// Relevé du temps total : un passage par minute, au plus quelques comptes
/// (un appel chacun, espacés) : 7 200 relevés par jour au plus, bien sous la
/// limite de 100 000 appels quotidiens de l'API Steam.
const PLAYTIME_EVERY: Duration = Duration::from_secs(60);
const PLAYTIME_PER_TICK: usize = 5;
const PLAYTIME_GAP: Duration = Duration::from_secs(2);
/// Session restée ouverte au-delà de ce délai sans nouvelle : arrêt du bot.
const STALE_AFTER: jiff::SignedDuration = jiff::SignedDuration::from_mins(5);

/// Lance la relève (si `STEAM_API_KEY` est réglée) et les relances d'accueil.
pub fn spawn(ctx: Context) {
    tokio::spawn(welcome_loop(ctx.clone()));
    let Some(key) = ctx.config.steam_api_key.clone() else {
        tracing::warn!("STEAM_API_KEY absente : relève Steam coupée (ni présence en jeu, ni temps de jeu)");
        return;
    };
    tokio::spawn(playtime_loop(ctx.clone(), key.clone()));
    tokio::spawn(poll_loop(ctx, key));
}

async fn welcome_loop(ctx: Context) {
    let mut interval = tokio::time::interval(WELCOME_EVERY);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        interval.tick().await;
        if let Err(error) = welcome::relaunch_due(&ctx).await {
            tracing::warn!(?error, "relances d'accueil Steam");
        }
    }
}

async fn poll_loop(ctx: Context, key: String) {
    match service::close_stale_sessions(&ctx.db, DbTime::now(), STALE_AFTER).await {
        Ok(0) => {}
        Ok(closed) => tracing::info!(closed, "sessions de jeu restées ouvertes closes au démarrage"),
        Err(error) => tracing::warn!(?error, "clôture des sessions de jeu restées ouvertes"),
    }
    let mut interval = tokio::time::interval(POLL_EVERY);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        interval.tick().await;
        let guilds = match store::poll_guilds(&ctx.db).await {
            Ok(guilds) => guilds,
            Err(error) => {
                tracing::warn!(?error, "relève Steam : lecture des serveurs");
                continue;
            }
        };
        for guild in guilds {
            if let Err(error) = poll_guild(&ctx, &key, &guild).await {
                tracing::warn!(?error, %guild, "relève Steam");
            }
        }
    }
}

async fn playtime_loop(ctx: Context, key: String) {
    let mut interval = tokio::time::interval(PLAYTIME_EVERY);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        interval.tick().await;
        if let Err(error) = read_playtimes(&ctx, &key).await {
            tracing::warn!(?error, "relevé du temps de jeu total Steam");
        }
    }
}

/// Relève le temps total des membres du clan qui n'ont pas été relevés depuis
/// un jour, au plus [`PLAYTIME_PER_TICK`] par passage. Un compte en échec passe
/// en fin de file ; clé refusée ou limite d'appels : le passage s'arrête, le
/// suivant reprend. Le direct n'est prévenu que si un relevé a changé.
async fn read_playtimes(ctx: &Ctx, key: &str) -> Result<()> {
    let now = DbTime::now();
    let mut room = PLAYTIME_PER_TICK;
    for guild in store::poll_guilds(&ctx.db).await? {
        if room == 0 {
            break;
        }
        let Some(guild_id) = guild.parse().ok().and_then(Id::<GuildMarker>::new_checked) else { continue };
        if !ctx.config.is_guild_allowed(guild_id) {
            continue;
        }
        // Membres du clan seulement : rien n'est relevé pour qui n'en est pas (ou plus).
        let clan = crate::modules::stats::service::clan_of(ctx, guild_id).await?;
        // Appels espacés : quelques comptes par minute, loin de la limite de Steam.
        let fetch = |steam_id: String| async move {
            tokio::time::sleep(PLAYTIME_GAP).await;
            api::owned_playtime(key, &steam_id).await
        };
        let pass = playtime::read_due(&ctx.db, &guild, &clan, room, now, fetch).await?;
        room = room.saturating_sub(pass.asked);
        if pass.changed {
            ctx.events.publish(&guild, crate::events::Topic::Steam);
        }
        if pass.halted {
            tracing::warn!(%guild, "temps total Steam : clé refusée ou limite d'appels, repris au passage suivant");
            break;
        }
    }
    Ok(())
}

fn user_id(raw: &str) -> Option<Id<UserMarker>> {
    raw.parse().ok().and_then(Id::new_checked)
}

/// Relève d'un serveur.
async fn poll_guild(ctx: &Ctx, key: &str, guild: &str) -> Result<()> {
    let Some(guild_id) = guild.parse().ok().and_then(Id::<GuildMarker>::new_checked) else {
        return Ok(());
    };
    if !ctx.config.is_guild_allowed(guild_id) {
        return Ok(());
    }
    // Steam en panne : le panneau est tout de même rafraîchi (équipes, membres déliés).
    let observed = observe_guild(ctx, key, guild, guild_id).await;
    let refreshed = panel::refresh(ctx, guild, false).await;
    observed.and(refreshed)
}

/// Relève Steam d'un serveur : présence, sessions, messages privés, direct.
async fn observe_guild(ctx: &Ctx, key: &str, guild: &str, guild_id: Id<GuildMarker>) -> Result<()> {
    let roster = service::roster(&ctx.db, guild).await?;
    if !roster.is_empty() {
        let ids: Vec<String> = roster.iter().map(|p| p.link.steam_id.clone()).collect();
        let summaries: HashMap<String, api::Summary> =
            api::summaries(key, &ids).await?.into_iter().map(|s| (s.steam_id.clone(), s)).collect();
        let now = DbTime::now();
        let notified = store::private_notified(&ctx.db, guild).await?;
        let mut changed = false;
        let mut started = Vec::new();
        let mut playing = HashSet::new();
        let guild_name =
            ctx.cache.guild(guild_id).map(|g| g.name().to_owned()).unwrap_or_else(|| "ton clan".to_owned());
        for presence in &roster {
            let link = &presence.link;
            // Compte inconnu de Steam (supprimé ?) : rien à enregistrer.
            let Some(summary) = summaries.get(&link.steam_id) else { continue };
            let state = summary.state();
            let change = service::observe(&ctx.db, guild, &link.user_id, &state, now).await?;
            changed |= change.state_changed;
            if state == State::InGame {
                playing.insert(link.user_id.clone());
                // Un compte masqué n'est pas annoncé à ses coéquipiers.
                if change.started && !link.hidden {
                    started.push(link.user_id.clone());
                }
            }
            let identity = (Some(summary.persona_name.as_str()), summary.avatar_url.as_deref());
            if identity != (link.persona_name.as_deref(), link.avatar_url.as_deref()) {
                service::remember_identity(
                    &ctx.db,
                    guild,
                    &link.user_id,
                    &summary.persona_name,
                    summary.avatar_url.as_deref(),
                )
                .await?;
                changed = true;
            }
            match decide::private_notice(&state, notified.contains(&link.user_id)) {
                PrivateNotice::Send => {
                    if let Some(user) = user_id(&link.user_id) {
                        let message = dm::private_profile(&guild_name, guild_id, &profile_url(&link.steam_id));
                        if let Err(error) = dm::send(ctx, user, &message).await {
                            tracing::warn!(?error, %user, "message « profil privé » impossible");
                        }
                    }
                    store::set_private_notified(&ctx.db, guild, &link.user_id, Some(now)).await?;
                }
                PrivateNotice::Clear => store::set_private_notified(&ctx.db, guild, &link.user_id, None).await?,
                PrivateNotice::Nothing => {}
            }
        }
        if !started.is_empty() {
            alert_watchers(ctx, guild, &guild_name, &started, &playing, now).await?;
        }
        if changed {
            ctx.events.publish(guild, crate::events::Topic::Steam);
        }
    }
    Ok(())
}

/// Prévient les abonnés dont un coéquipier vient de lancer le jeu.
async fn alert_watchers(
    ctx: &Ctx,
    guild: &str,
    guild_name: &str,
    started: &[String],
    playing: &HashSet<String>,
    now: DbTime,
) -> Result<()> {
    let watchers = store::watchers(&ctx.db, guild).await?;
    if watchers.is_empty() {
        return Ok(());
    }
    let mut teams = Vec::new();
    for cycle in crate::modules::cycle::service::active(&ctx.db, guild).await? {
        teams.extend(crate::modules::equipes::service::board(&ctx.db, guild, &cycle.id).await?);
    }
    let last = store::watch_notices(&ctx.db, guild).await?;
    for (watcher, teammate) in decide::watch_alerts(started, &teams, &watchers, playing, &last, now) {
        // Selon ses notifications : message privé, mention dans le fil de l'équipe, ou rien.
        let thread = teams
            .iter()
            .find(|team| [&watcher, &teammate].iter().all(|user| team.members.iter().any(|m| &&m.user_id == user)))
            .and_then(|team| team.thread_id.as_deref())
            .and_then(parse_id);
        let call = |users: &[String]| send::mention_line(users, &format!("<@{teammate}> vient de lancer ROB RUN."));
        let notice = Notice { dm: dm::teammate_playing(guild_name, &teammate), channel: thread, mention: &call };
        if let Err(error) = send::deliver(ctx, guild, Kind::TeamOnline, std::slice::from_ref(&watcher), &notice).await {
            tracing::warn!(?error, %watcher, "alerte « coéquipier en jeu » impossible");
        }
        store::record_watch_notice(&ctx.db, guild, &watcher, &teammate, now).await?;
    }
    Ok(())
}
