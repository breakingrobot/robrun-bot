//! Temps de jeu suivi par le bot, pour le site : par membre et par jour (heure
//! de Paris) sur une période, et par membre sur un cycle.

use crate::modules::cycle::service::Cycle;
use crate::util::time::{DbTime, TIMEZONE};
use anyhow::Result;
use chrono::NaiveDate;
use sqlx::SqlitePool;
use std::collections::BTreeMap;

/// Temps de jeu d'un membre sur un jour de Paris.
#[allow(dead_code)] // Lu par l'API du site (lot 1, pages Membres et Cycles), pas encore branchée.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DailyPlaytime {
    pub user_id: String,
    pub day: NaiveDate,
    pub seconds: i64,
}

/// Découpe une période aux minuits de Paris : secondes passées chaque jour.
pub fn split_by_day(start: DbTime, end: DbTime) -> Vec<(NaiveDate, i64)> {
    let mut parts = Vec::new();
    let mut cursor = start.0;
    while cursor < end.0 {
        let day = cursor.with_timezone(&TIMEZONE).date_naive();
        // Minuit suivant à Paris ; un minuit inexistant n'arrive pas en Europe/Paris.
        let next_midnight = day
            .succ_opt()
            .and_then(|next| next.and_hms_opt(0, 0, 0))
            .and_then(|naive| naive.and_local_timezone(TIMEZONE).earliest())
            .map_or(end.0, |midnight| midnight.with_timezone(&chrono::Utc));
        let stop = next_midnight.min(end.0);
        parts.push((day, (stop - cursor).num_seconds()));
        cursor = stop;
    }
    parts
}

/// Sessions de jeu du serveur qui recouvrent `[from, to[`, rognées à la période.
async fn sessions(
    db: &SqlitePool,
    guild: &str,
    user: Option<&str>,
    from: DbTime,
    to: DbTime,
) -> Result<Vec<(String, DbTime, DbTime)>> {
    let rows: Vec<(String, DbTime, DbTime)> = sqlx::query_as(
        r#"SELECT "userId", "startedAt", COALESCE("endedAt", "lastSeenAt") FROM "PlaySession"
           WHERE "guildId" = ?1 AND (?2 IS NULL OR "userId" = ?2)
             AND "startedAt" < ?3 AND COALESCE("endedAt", "lastSeenAt") > ?4
           ORDER BY "userId", "startedAt""#,
    )
    .bind(guild)
    .bind(user)
    .bind(to)
    .bind(from)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(user, start, end)| (user, start.max(from), end.min(to))).collect())
}

/// Temps de jeu par membre et par jour de Paris entre `from` et `to`, d'un
/// membre ou de tout le serveur. Les jours sans jeu sont absents.
#[allow(dead_code)] // Voir `DailyPlaytime`.
pub async fn daily(
    db: &SqlitePool,
    guild: &str,
    user: Option<&str>,
    from: DbTime,
    to: DbTime,
) -> Result<Vec<DailyPlaytime>> {
    let mut totals: BTreeMap<(String, NaiveDate), i64> = BTreeMap::new();
    for (user_id, start, end) in sessions(db, guild, user, from, to).await? {
        for (day, seconds) in split_by_day(start, end) {
            *totals.entry((user_id.clone(), day)).or_default() += seconds;
        }
    }
    Ok(totals.into_iter().map(|((user_id, day), seconds)| DailyPlaytime { user_id, day, seconds }).collect())
}

/// Temps de jeu de chaque membre sur un cycle (de l'ouverture au wipe), en
/// secondes, les plus assidus d'abord.
#[allow(dead_code)] // Voir `DailyPlaytime`.
pub async fn cycle_totals(db: &SqlitePool, guild: &str, cycle: &Cycle) -> Result<Vec<(String, i64)>> {
    let mut totals: BTreeMap<String, i64> = BTreeMap::new();
    for (user_id, start, end) in sessions(db, guild, None, cycle.opened_at, cycle.wipe_at).await? {
        *totals.entry(user_id).or_default() += (end.0 - start.0).num_seconds().max(0);
    }
    let mut totals: Vec<(String, i64)> = totals.into_iter().collect();
    totals.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Ok(totals)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::steam::{State, service::observe};
    use chrono::TimeZone as _;

    /// Heure de Paris (UTC+1 en décembre).
    fn paris(day: u32, hour: u32, minute: u32) -> DbTime {
        DbTime(TIMEZONE.with_ymd_and_hms(2026, 12, day, hour, minute, 0).unwrap().with_timezone(&chrono::Utc))
    }

    fn date(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    #[test]
    fn a_session_across_midnight_counts_on_both_days() {
        let split = split_by_day(paris(5, 23, 30), paris(6, 0, 45));
        assert_eq!(split, [(date(5), 30 * 60), (date(6), 45 * 60)]);
        assert!(split_by_day(paris(5, 10, 0), paris(5, 10, 0)).is_empty());
    }

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("steam-stats-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    /// Session de jeu de `user` entre deux instants.
    async fn play(db: &SqlitePool, guild: &str, user: &str, from: DbTime, to: DbTime) {
        observe(db, guild, user, &State::InGame, from).await.unwrap();
        observe(db, guild, user, &State::Offline, to).await.unwrap();
    }

    #[tokio::test]
    async fn playtime_per_member_and_per_day() {
        let (db, dir) = temp_db().await;
        play(&db, "g1", "u1", paris(5, 23, 0), paris(6, 1, 0)).await;
        play(&db, "g1", "u1", paris(6, 20, 0), paris(6, 21, 0)).await;
        play(&db, "g1", "u2", paris(6, 10, 0), paris(6, 10, 30)).await;
        play(&db, "g2", "u1", paris(6, 10, 0), paris(6, 12, 0)).await;

        let rows = daily(&db, "g1", None, paris(5, 0, 0), paris(8, 0, 0)).await.unwrap();
        let seen: Vec<(&str, NaiveDate, i64)> = rows.iter().map(|r| (r.user_id.as_str(), r.day, r.seconds)).collect();
        assert_eq!(seen, [("u1", date(5), 3600), ("u1", date(6), 2 * 3600), ("u2", date(6), 1800)]);

        // Un seul membre, et une période qui coupe une session.
        let rows = daily(&db, "g1", Some("u1"), paris(6, 0, 30), paris(6, 20, 30)).await.unwrap();
        let seen: Vec<(NaiveDate, i64)> = rows.iter().map(|r| (r.day, r.seconds)).collect();
        assert_eq!(seen, [(date(6), 30 * 60 + 30 * 60)]);
        // Borné au serveur.
        assert!(daily(&db, "g3", None, paris(5, 0, 0), paris(8, 0, 0)).await.unwrap().is_empty());

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn playtime_per_member_on_a_cycle() {
        use crate::modules::cycle::service::{self as cycles, NewCycle, Opened, WipeSource};
        let (db, dir) = temp_db().await;
        let new = NewCycle {
            guild: "g1",
            server_id: "EU-0 1810",
            server_name: None,
            opened_at: paris(5, 18, 0),
            wipe_at: paris(12, 18, 0),
            source: WipeSource::Computed,
            by: "lead",
        };
        let Opened::New(cycle) = cycles::open(&db, new, paris(5, 18, 0)).await.unwrap() else { panic!("cycle ouvert") };
        // Avant l'ouverture : seule la part dans le cycle compte.
        play(&db, "g1", "u1", paris(5, 17, 0), paris(5, 19, 0)).await;
        play(&db, "g1", "u2", paris(7, 20, 0), paris(7, 23, 0)).await;
        play(&db, "g2", "u3", paris(7, 20, 0), paris(7, 23, 0)).await;

        let totals = cycle_totals(&db, "g1", &cycle).await.unwrap();
        assert_eq!(totals, [("u2".to_owned(), 3 * 3600), ("u1".to_owned(), 3600)], "les plus assidus d'abord");

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
