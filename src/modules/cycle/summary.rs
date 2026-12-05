//! Bilan d'un cycle : rassemblé à la clôture, objectifs gardés dans l'archive.

use super::notice::Summary;
use super::service::{self, Cycle};
use crate::modules::{equipes, stats, steam};
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;
use std::collections::HashSet;

/// Rassemble le bilan d'un cycle : temps de jeu de chaque membre lié sur la
/// durée du cycle, équipes, objectifs du jour et distinctions des membres
/// actuels du clan (`clan`).
pub async fn build(
    db: &SqlitePool,
    guild: &str,
    cycle: &Cycle,
    clan: &HashSet<String>,
    now: DbTime,
) -> Result<Summary> {
    let mut playtime = Vec::new();
    for presence in steam::service::roster(db, guild).await? {
        let user = presence.link.user_id;
        let seconds = steam::service::playtime(db, guild, &user, cycle.opened_at, cycle.wipe_at).await?;
        if seconds > 0 {
            playtime.push((user, seconds));
        }
    }
    playtime.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Ok(Summary {
        cycle: cycle.clone(),
        playtime,
        teams: equipes::service::board(db, guild, &cycle.id).await?,
        goals: service::goals(db, guild).await?,
        awards: stats::service::award_lines(db, guild, cycle, clan, now).await?,
    })
}

/// Garde les objectifs du cycle dans l'archive (une fois par cycle).
pub async fn archive_goals(
    db: &SqlitePool,
    guild: &str,
    cycle_id: &str,
    goals: &[(u8, String)],
    now: DbTime,
) -> Result<()> {
    sqlx::query(
        r#"INSERT INTO "CycleSummary" ("cycleId", "guildId", "goals", "createdAt") VALUES (?, ?, ?, ?)
           ON CONFLICT ("cycleId") DO NOTHING"#,
    )
    .bind(cycle_id)
    .bind(guild)
    .bind(serde_json::to_string(goals)?)
    .bind(now)
    .execute(db)
    .await?;
    Ok(())
}

/// Objectifs gardés d'un cycle clos ; `None` sans bilan.
#[allow(dead_code)] // Pour la page Cycles du site (archive).
pub async fn archived_goals(db: &SqlitePool, guild: &str, cycle_id: &str) -> Result<Option<Vec<(u8, String)>>> {
    let row: Option<(String,)> =
        sqlx::query_as(r#"SELECT "goals" FROM "CycleSummary" WHERE "guildId" = ? AND "cycleId" = ?"#)
            .bind(guild)
            .bind(cycle_id)
            .fetch_optional(db)
            .await?;
    row.map(|(json,)| serde_json::from_str(&json).map_err(Into::into)).transpose()
}
