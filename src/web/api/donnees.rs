//! Requêtes en base propres aux pages du lot 1 (cycles, équipes, membres) :
//! archive paginée, cycle seul, temps de jeu par jour et par membre, équipes
//! d'un membre. Toutes bornées au serveur Discord (`"guildId"`).

use crate::{
    modules::{cycle::service::Cycle, equipes::service::Role},
    util::time::{DbTime, paris_day_start},
};
use anyhow::Result;
use chrono::{Duration, NaiveDate};
use sqlx::SqlitePool;
use std::collections::HashMap;

const CYCLE_COLUMNS: &str = r#""id", "serverId", "serverName", "openedAt", "wipeAt", "wipeSource", "remindedDayAt", "remindedHourAt", "closedAt""#;

/// Un cycle du serveur Discord, en cours ou clos.
pub async fn cycle(db: &SqlitePool, guild: &str, id: &str) -> Result<Option<Cycle>> {
    Ok(sqlx::query_as(&format!(r#"SELECT {CYCLE_COLUMNS} FROM "Cycle" WHERE "guildId" = ? AND "id" = ?"#))
        .bind(guild)
        .bind(id)
        .fetch_optional(db)
        .await?)
}

/// Cycles clos, le plus récent d'abord, par page ; et leur nombre.
pub async fn archive_page(db: &SqlitePool, guild: &str, limit: i64, offset: i64) -> Result<(Vec<Cycle>, i64)> {
    let (total,): (i64,) =
        sqlx::query_as(r#"SELECT COUNT(*) FROM "Cycle" WHERE "guildId" = ? AND "closedAt" IS NOT NULL"#)
            .bind(guild)
            .fetch_one(db)
            .await?;
    let rows = sqlx::query_as(&format!(
        r#"SELECT {CYCLE_COLUMNS} FROM "Cycle" WHERE "guildId" = ? AND "closedAt" IS NOT NULL
           ORDER BY "closedAt" DESC, "id" LIMIT ? OFFSET ?"#
    ))
    .bind(guild)
    .bind(limit)
    .bind(offset)
    .fetch_all(db)
    .await?;
    Ok((rows, total))
}

/// Proposition pour laquelle le membre a voté.
pub async fn vote_of(db: &SqlitePool, guild: &str, user: &str) -> Result<Option<String>> {
    let row: Option<(String,)> =
        sqlx::query_as(r#"SELECT "proposalId" FROM "CycleVote" WHERE "guildId" = ? AND "userId" = ?"#)
            .bind(guild)
            .bind(user)
            .fetch_optional(db)
            .await?;
    Ok(row.map(|(id,)| id))
}

/// Sessions de jeu (membre, début, fin) qui recouvrent `[from, to[`. Une
/// session en cours compte jusqu'au dernier passage.
async fn sessions(
    db: &SqlitePool,
    guild: &str,
    user: Option<&str>,
    from: DbTime,
    to: DbTime,
) -> Result<Vec<(String, DbTime, DbTime)>> {
    Ok(sqlx::query_as(
        r#"SELECT "userId", "startedAt", COALESCE("endedAt", "lastSeenAt") FROM "PlaySession"
           WHERE "guildId" = ?1 AND (?2 IS NULL OR "userId" = ?2)
             AND "startedAt" < ?3 AND COALESCE("endedAt", "lastSeenAt") > ?4"#,
    )
    .bind(guild)
    .bind(user)
    .bind(to)
    .bind(from)
    .fetch_all(db)
    .await?)
}

/// Secondes de `[start, end[` comprises dans `[from, to[`.
fn overlap(start: DbTime, end: DbTime, from: DbTime, to: DbTime) -> i64 {
    (end.0.min(to.0) - start.0.max(from.0)).num_seconds().max(0)
}

/// Temps de jeu d'un membre par jour de Paris, `days` jours à partir de
/// `first_day` (inclus), en secondes. Une session à cheval sur minuit compte
/// pour chacun des deux jours ; un jour sans jeu vaut 0.
pub async fn playtime_by_day(
    db: &SqlitePool,
    guild: &str,
    user: &str,
    first_day: NaiveDate,
    days: u32,
) -> Result<Vec<(NaiveDate, i64)>> {
    let day_list: Vec<NaiveDate> = first_day.iter_days().take(days as usize).collect();
    let Some(last) = day_list.last() else {
        return Ok(Vec::new());
    };
    let (from, to) = (paris_day_start(first_day), paris_day_start(*last + Duration::days(1)));
    let sessions = sessions(db, guild, Some(user), from, to).await?;
    Ok(day_list
        .into_iter()
        .map(|day| {
            // Bornes de Paris : un jour de changement d'heure dure 23 ou 25 heures.
            let (start, end) = (paris_day_start(day), paris_day_start(day + Duration::days(1)));
            (day, sessions.iter().map(|(_, a, b)| overlap(*a, *b, start, end)).sum())
        })
        .collect())
}

/// Temps de jeu de chaque membre entre `from` et `to`, en secondes (membres
/// sans jeu absents).
pub async fn playtime_by_member(
    db: &SqlitePool,
    guild: &str,
    from: DbTime,
    to: DbTime,
) -> Result<HashMap<String, i64>> {
    let mut totals: HashMap<String, i64> = HashMap::new();
    for (user, start, end) in sessions(db, guild, None, from, to).await? {
        *totals.entry(user).or_default() += overlap(start, end, from, to);
    }
    totals.retain(|_, seconds| *seconds > 0);
    Ok(totals)
}

/// Place d'un membre dans une équipe d'un cycle en cours.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Membership {
    #[sqlx(rename = "teamId")]
    pub team_id: String,
    pub name: String,
    pub color: Option<u32>,
    #[sqlx(rename = "cycleId")]
    pub cycle_id: String,
    #[sqlx(rename = "serverId")]
    pub server_id: String,
    pub role: Role,
    #[sqlx(rename = "captainId")]
    pub captain_id: String,
}

/// Équipes d'un membre dans les cycles en cours du serveur Discord, le
/// prochain wipe d'abord.
pub async fn teams_of(db: &SqlitePool, guild: &str, user: &str) -> Result<Vec<Membership>> {
    Ok(sqlx::query_as(
        r#"SELECT t."id" AS "teamId", t."name", t."color", t."cycleId", c."serverId", m."role", t."captainId"
           FROM "TeamMember" m
           JOIN "Team" t ON t."id" = m."teamId"
           JOIN "Cycle" c ON c."id" = t."cycleId" AND c."guildId" = t."guildId"
           WHERE t."guildId" = ? AND m."userId" = ? AND c."closedAt" IS NULL
           ORDER BY c."wipeAt", m."role" = 'TITULAIRE' DESC, t."name""#,
    )
    .bind(guild)
    .bind(user)
    .fetch_all(db)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::steam::{State, service as steam};
    use chrono::TimeZone as _;

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("site-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    /// Heure de Paris en décembre (UTC+1).
    fn paris(day: u32, hour: u32, minute: u32) -> DbTime {
        DbTime(chrono::Utc.with_ymd_and_hms(2026, 12, day, hour, minute, 0).unwrap() - Duration::hours(1))
    }

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
    }

    #[tokio::test]
    async fn playtime_is_counted_per_paris_day() {
        let (db, dir) = temp_db().await;
        let play = |user: &'static str, guild: &'static str, from: DbTime, to: DbTime| {
            let db = db.clone();
            async move {
                steam::observe(&db, guild, user, &State::InGame, from).await.unwrap();
                steam::observe(&db, guild, user, &State::Offline, to).await.unwrap();
            }
        };
        // Le 2 : une heure. Du 3 à 23 h au 4 à 1 h : une heure sur chaque jour.
        play("u1", "g1", paris(2, 20, 0), paris(2, 21, 0)).await;
        play("u1", "g1", paris(3, 23, 0), paris(4, 1, 0)).await;
        // Un autre membre, un autre serveur : pas comptés.
        play("u2", "g1", paris(2, 10, 0), paris(2, 12, 0)).await;
        play("u1", "g2", paris(2, 10, 0), paris(2, 12, 0)).await;
        // Session en cours : jusqu'au dernier passage.
        steam::observe(&db, "g1", "u1", &State::InGame, paris(5, 18, 0)).await.unwrap();
        steam::observe(&db, "g1", "u1", &State::InGame, paris(5, 18, 30)).await.unwrap();

        let seen = playtime_by_day(&db, "g1", "u1", day(1), 5).await.unwrap();
        assert_eq!(seen, [(day(1), 0), (day(2), 3600), (day(3), 3600), (day(4), 3600), (day(5), 1800)]);
        assert!(playtime_by_day(&db, "g1", "u1", day(1), 0).await.unwrap().is_empty());

        // Par membre sur une fenêtre : la part recouverte seulement.
        let totals = playtime_by_member(&db, "g1", paris(2, 0, 0), paris(4, 0, 0)).await.unwrap();
        assert_eq!(totals, HashMap::from([("u1".to_owned(), 7200), ("u2".to_owned(), 7200)]));

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
