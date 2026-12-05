//! Tâche de fond de la recherche de mates, chaque minute : une recherche qui
//! ne se remplit pas en une heure est close d'office, un groupe formé quitte
//! le tableau au bout de 3 h. Le vocal du groupe, lui, suit les vocaux
//! temporaires : supprimé quand il se vide.

use super::{Watch, actions, plan, service};
use crate::{
    context::{Context, Ctx},
    util::time::DbTime,
};
use anyhow::Result;
use std::time::Duration;

const INTERVAL: Duration = Duration::from_secs(60);

/// Lance la tâche.
pub fn spawn(ctx: Context) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            if let Err(error) = tick(&ctx, DbTime::now()).await {
                tracing::error!(?error, "tâche de la recherche de mates");
            }
        }
    });
    tracing::info!("tâche de la recherche de mates démarrée (recherches expirées, groupes formés)");
}

async fn tick(ctx: &Ctx, now: DbTime) -> Result<()> {
    for search in service::watched_everywhere(&ctx.db).await? {
        let watch = Watch { created_at: search.created_at, filled_at: search.filled_at, closed: !search.is_open() };
        if plan(&watch, now).is_some()
            && let Err(error) = actions::auto_close(ctx, &search).await
        {
            tracing::warn!(guild = %search.guild_id, search_id = %search.id, ?error, "recherche de mates : clôture impossible");
        }
    }
    Ok(())
}
