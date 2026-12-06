//! Panneau permanent des classements : publié dans le salon réglé
//! (`/config stats`), édité en place, republié s'il a disparu. Rafraîchi après
//! ce qui change les chiffres (op ou alerte close, déclaration, cycle ouvert
//! ou clos, départ) et toutes les 10 minutes pour le temps de jeu, seulement
//! si son rendu a changé : l'API Discord n'est pas sollicitée pour rien.

use super::{
    Category, config, default_cycle, last_closed, rank,
    service::{self, Period},
    views::{self, Board},
};
use crate::{
    context::{Context, Ctx},
    discord::{
        droits,
        messages::{self, Outgoing, parse_id},
        site,
    },
    util::time::DbTime,
};
use anyhow::Result;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;
use twilight_model::id::{
    Id,
    marker::{ChannelMarker, GuildMarker},
};

/// Cycles lus pour choisir celui montré et le dernier clos.
const CYCLES_READ: i64 = 10;
/// Passage périodique : le temps de jeu avance sans événement.
const INTERVAL: Duration = Duration::from_secs(10 * 60);
/// Un passage sur six (toutes les heures) réédite même sans changement, pour
/// republier un panneau supprimé à la main.
const FORCE_EVERY: u32 = 6;

/// Dernier rendu publié par serveur : un panneau inchangé n'est pas réédité.
static SEEN: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Mutex::default);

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
            Some((service::period_label(Some(closed)), service::award_lines(db, &guild, closed, &members, now).await?))
        }
        None => None,
    };
    Ok(Board { period: service::period_label(cycle), all_time: cycle.is_none(), boards, collective, previous })
}

/// Publie le panneau dans son salon (édité, ou republié s'il a disparu), sauf
/// s'il est identique au dernier publié et que `force` est faux. `Ok(Err(…))` :
/// le bot n'a pas les droits dans le salon, rien n'est tenté.
pub async fn publish(ctx: &Ctx, guild: &str, force: bool) -> Result<Result<(), String>> {
    let settings = config::get(&ctx.db, guild).await?;
    let (Some(guild_id), Some(channel_id)) =
        (parse_id::<GuildMarker>(guild), settings.channel_id.as_deref().and_then(parse_id::<ChannelMarker>))
    else {
        remember(guild, None);
        return Ok(Ok(()));
    };
    if let Some(problem) = droits::panel_problem(ctx, channel_id) {
        return Ok(Err(problem));
    }
    let shown = board(ctx, guild_id, false, DbTime::now()).await?;
    let components = views::panel(&shown, site::button(ctx, guild_id, site::Page::Classements));
    let rendered = serde_json::to_string(&components)?;
    let known = settings.panel_message_id.as_deref().and_then(parse_id);
    if !force && known.is_some() && seen(guild).as_deref() == Some(rendered.as_str()) {
        return Ok(Ok(()));
    }
    if let Some(message_id) = messages::upsert(ctx, channel_id, known, &Outgoing::components_v2(components)).await? {
        config::set_panel_message(&ctx.db, guild, &message_id.to_string()).await?;
    }
    remember(guild, Some(rendered));
    Ok(Ok(()))
}

/// Après un changement des chiffres : met le panneau à jour s'il a changé,
/// sans faire échouer l'action qui l'appelle.
pub async fn refresh(ctx: &Ctx, guild: &str) {
    match publish(ctx, guild, false).await {
        Ok(Ok(())) => {}
        Ok(Err(problem)) => tracing::debug!(%guild, %problem, "panneau des classements : droits manquants"),
        Err(error) => tracing::warn!(%guild, ?error, "panneau des classements : mise à jour impossible"),
    }
}

/// [`refresh`] en tâche de fond (écriture du site, déclaration).
pub fn refresh_in_background(ctx: &Context, guild: &str) {
    let (ctx, guild) = (ctx.clone(), guild.to_owned());
    tokio::spawn(async move { refresh(&ctx, &guild).await });
}

/// Retire le panneau publié (`/config stats arreter:true`).
pub async fn remove(ctx: &Ctx, channel: Option<&str>, message: Option<&str>) {
    if let (Some(channel_id), Some(message_id)) = (channel.and_then(parse_id), message.and_then(parse_id)) {
        messages::delete_quietly(ctx, channel_id, message_id).await;
    }
}

/// Lance le passage périodique (au démarrage, puis toutes les 10 minutes).
pub fn spawn(ctx: Context) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut passes: u32 = 0;
        loop {
            ticker.tick().await;
            // Le premier passage (démarrage) republie un panneau disparu pendant l'arrêt.
            let force = passes.is_multiple_of(FORCE_EVERY);
            passes = passes.wrapping_add(1);
            match config::guilds_with_panel(&ctx.db).await {
                Ok(guilds) => {
                    for guild in guilds {
                        match publish(&ctx, &guild, force).await {
                            Ok(Ok(())) => {}
                            Ok(Err(problem)) => {
                                tracing::debug!(%guild, %problem, "panneau des classements : droits manquants")
                            }
                            Err(error) => {
                                tracing::warn!(%guild, ?error, "panneau des classements : passage impossible")
                            }
                        }
                    }
                }
                Err(error) => tracing::error!(?error, "lecture des panneaux des classements"),
            }
        }
    });
    tracing::info!("tâche des classements démarrée (panneau toutes les 10 minutes)");
}
