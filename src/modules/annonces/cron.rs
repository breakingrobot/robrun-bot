//! Tâche de fond des annonces : relevé de Steam toutes les 15 minutes et
//! publication des nouvelles annonces dans le salon de chaque serveur.

use super::actions;
use crate::context::Context;
use std::time::Duration;

/// Assez souvent pour qu'un patch arrive vite, assez peu pour ménager Steam.
const INTERVAL: Duration = Duration::from_secs(15 * 60);

/// Lance la tâche.
pub fn spawn(ctx: Context) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            if let Err(error) = actions::sync_all(&ctx).await {
                tracing::warn!(?error, "tâche des annonces Steam");
            }
        }
    });
    tracing::info!("tâche des annonces Steam démarrée (relevé toutes les 15 min)");
}
