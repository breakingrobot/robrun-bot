//! Tâche de fond des minuteurs, toutes les 15 secondes : message privé à
//! l'échéance (une seule fois), tableau du clan à jour, oubli des minuteurs
//! terminés depuis plus de deux jours.

use super::{forget_before, notify_due, service};
use crate::{
    context::{Context, Ctx},
    util::time::DbTime,
};
use anyhow::Result;
use std::{collections::BTreeSet, time::Duration};

const INTERVAL: Duration = Duration::from_secs(15);

/// Lance la tâche.
pub fn spawn(ctx: Context) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            if let Err(error) = tick(&ctx, DbTime::now()).await {
                tracing::error!(?error, "tâche des minuteurs");
            }
        }
    });
    tracing::info!("tâche des minuteurs démarrée (échéances, tableau du clan)");
}

async fn tick(ctx: &Ctx, now: DbTime) -> Result<()> {
    let mut touched = BTreeSet::new();
    for timer in service::due(&ctx.db, now).await? {
        // Réclamé d'abord : le message privé ne part qu'une fois, même si l'envoi échoue.
        if service::claim(&ctx.db, &timer.guild_id, &timer.id, now).await? {
            notify_due(ctx, &timer).await;
            touched.insert(timer.guild_id.clone());
        }
    }
    for guild in touched {
        super::publish::refresh_panel(ctx, &guild).await;
    }
    service::forget(&ctx.db, forget_before(now)).await?;
    Ok(())
}
