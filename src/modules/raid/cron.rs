//! Tâche de fond de l'alerte raid, toutes les 10 secondes : appel au rôle
//! Défense au bout d'une minute sans « J'arrive », clôture d'office au bout de
//! 2 h, suppression du vocal de défense (retentée 1 h au plus si Discord la
//! refuse).

use super::{
    Step, Watch, actions, plan, publish,
    service::{self, Alert},
    voice_removal_given_up,
};
use crate::{
    context::{Context, Ctx},
    util::time::DbTime,
};
use anyhow::Result;
use std::time::Duration;

/// Assez court pour que l'appel tombe à la minute.
const INTERVAL: Duration = Duration::from_secs(10);

/// Lance la tâche.
pub fn spawn(ctx: Context) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            if let Err(error) = tick(&ctx, DbTime::now()).await {
                tracing::error!(?error, "tâche de l'alerte raid");
            }
        }
    });
    tracing::info!("tâche de l'alerte raid démarrée (appel au rôle, clôture d'office, vocaux)");
}

async fn tick(ctx: &Ctx, now: DbTime) -> Result<()> {
    for alert in service::watched_everywhere(&ctx.db).await? {
        let responders = service::responders(&ctx.db, &alert.guild_id, &alert.id).await?.len();
        let watch = Watch {
            raised_at: alert.raised_at,
            escalated_at: alert.escalated_at,
            responders,
            closed_at: alert.closed_at,
            has_voice: alert.voice_channel_id.is_some(),
        };
        for step in plan(&watch, now) {
            if let Err(error) = run(ctx, &alert, step, now).await {
                tracing::warn!(guild = %alert.guild_id, alert_id = %alert.id, ?step, ?error, "alerte raid : étape impossible");
            }
        }
    }
    Ok(())
}

async fn run(ctx: &Ctx, alert: &Alert, step: Step, now: DbTime) -> Result<()> {
    match step {
        Step::Escalate => {
            actions::escalate(ctx, alert).await?;
        }
        Step::AutoClose => {
            actions::auto_close(ctx, alert).await?;
        }
        Step::RemoveVoice => {
            let Some(voice) = &alert.voice_channel_id else { return Ok(()) };
            let given_up = alert.closed_at.is_some_and(|closed| voice_removal_given_up(closed, now));
            if publish::drop_voice(ctx, voice).await || given_up {
                service::forget_voice(&ctx.db, &alert.guild_id, &alert.id).await?;
            }
        }
    }
    Ok(())
}
