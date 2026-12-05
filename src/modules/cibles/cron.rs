//! Tâche de fond des cibles de raid, chaque minute : au wipe (cycle clos), les
//! cibles du cycle sont closes et leurs fiches verrouillées.

use super::actions;
use crate::context::Context;
use std::time::Duration;

const INTERVAL: Duration = Duration::from_secs(60);

/// Lance la tâche.
pub fn spawn(ctx: Context) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            if let Err(error) = actions::close_wiped(&ctx).await {
                tracing::error!(?error, "tâche des cibles de raid");
            }
        }
    });
    tracing::info!("tâche des cibles de raid démarrée (clôture au wipe chaque minute)");
}
