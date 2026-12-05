//! Temps de jeu suivi par le bot, pour le site : par membre et par jour (heure
//! de Paris) sur une période, et par membre sur un cycle.

use crate::modules::cycle::service::Cycle;
use crate::util::time::{DbTime, TIMEZONE};
use anyhow::Result;
use chrono::NaiveDate;
use chrono::{Datelike as _, DurationRound as _, Timelike as _};
use sqlx::SqlitePool;
use std::collections::{BTreeMap, HashMap, HashSet};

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

/// Découpe une période aux heures pleines : secondes passées dans chaque heure
/// de Paris, avec le jour de la semaine (lundi = 0). Les décalages de Paris
/// sont des heures entières : les heures pleines UTC tombent sur celles de Paris.
pub fn split_by_hour(start: DbTime, end: DbTime) -> Vec<(u8, u8, i64)> {
    // À la seconde près : les morceaux s'additionnent alors exactement.
    let second = chrono::Duration::seconds(1);
    let (start, end) =
        (start.0.duration_trunc(second).unwrap_or(start.0), end.0.duration_trunc(second).unwrap_or(end.0));
    let mut parts = Vec::new();
    let mut cursor = start;
    while cursor < end {
        let hour_start = cursor.duration_trunc(chrono::Duration::hours(1)).unwrap_or(cursor);
        let stop = (hour_start + chrono::Duration::hours(1)).min(end);
        let local = cursor.with_timezone(&TIMEZONE);
        let weekday = local.weekday().num_days_from_monday() as u8;
        parts.push((weekday, local.hour() as u8, (stop - cursor).num_seconds()));
        cursor = stop;
    }
    parts
}

/// Case de la carte de chaleur : un jour de la semaine à une heure de Paris.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeatCell {
    /// Lundi = 0, dimanche = 6.
    pub weekday: u8,
    /// Heure de Paris, 0 à 23.
    pub hour: u8,
    /// Temps de jeu cumulé de tous les membres dans cette case sur la période.
    pub seconds: i64,
    /// Membres différents vus en jeu dans cette case sur la période.
    pub players: i64,
}

/// Carte de chaleur des heures de connexion du clan entre `from` et `to` :
/// les 168 cases de la semaine, lundi 0 h d'abord. Les membres de `skip`
/// (comptes masqués à la personne qui regarde) n'y comptent pas.
pub async fn heatmap(
    db: &SqlitePool,
    guild: &str,
    from: DbTime,
    to: DbTime,
    skip: &HashSet<String>,
) -> Result<Vec<HeatCell>> {
    let mut seconds = [[0_i64; 24]; 7];
    let mut players: Vec<Vec<HashSet<String>>> = vec![vec![HashSet::new(); 24]; 7];
    for (user, start, end) in sessions(db, guild, None, from, to).await? {
        if skip.contains(&user) {
            continue;
        }
        for (weekday, hour, part) in split_by_hour(start, end) {
            let (d, h) = (usize::from(weekday), usize::from(hour));
            seconds[d][h] += part;
            players[d][h].insert(user.clone());
        }
    }
    Ok((0..7_u8)
        .flat_map(|weekday| (0..24_u8).map(move |hour| (weekday, hour)))
        .map(|(weekday, hour)| {
            let (d, h) = (usize::from(weekday), usize::from(hour));
            HeatCell { weekday, hour, seconds: seconds[d][h], players: players[d][h].len() as i64 }
        })
        .collect())
}

/// Fin de la dernière session de jeu de chaque membre du serveur (dernier
/// passage pour une session en cours) : la base du filtre d'inactivité.
pub async fn last_sessions(db: &SqlitePool, guild: &str) -> Result<HashMap<String, DbTime>> {
    let rows: Vec<(String, DbTime)> = sqlx::query_as(
        r#"SELECT "userId", MAX(COALESCE("endedAt", "lastSeenAt")) FROM "PlaySession"
           WHERE "guildId" = ? GROUP BY "userId""#,
    )
    .bind(guild)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().collect())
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
    use crate::modules::steam::{State, service::observe_linked};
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

    #[test]
    fn a_session_is_cut_at_each_paris_hour() {
        // Samedi 5 décembre 23 h 30 → dimanche 0 h 45 (lundi = 0).
        let split = split_by_hour(paris(5, 23, 30), paris(6, 0, 45));
        assert_eq!(split, [(5, 23, 30 * 60), (6, 0, 45 * 60)]);
        assert_eq!(split_by_hour(paris(7, 10, 15), paris(7, 10, 20)), [(0, 10, 5 * 60)]);
        assert!(split_by_hour(paris(5, 10, 0), paris(5, 10, 0)).is_empty());
        // Fractions de seconde : la somme des morceaux reste la durée de la session.
        let half = chrono::Duration::milliseconds(600);
        let parts = split_by_hour(
            DbTime(paris(5, 9, 40).0 + half),
            DbTime(paris(5, 10, 0).0 + half + chrono::Duration::minutes(10)),
        );
        assert_eq!(parts.iter().map(|p| p.2).sum::<i64>(), 30 * 60);
    }

    #[test]
    fn hours_follow_paris_across_the_summer_time_change() {
        // 29 mars 2026, 1 h 30 → 3 h 30 à Paris : une heure réelle sautée (2 h n'existe pas).
        let start = DbTime(TIMEZONE.with_ymd_and_hms(2026, 3, 29, 1, 30, 0).unwrap().with_timezone(&chrono::Utc));
        let end = DbTime(TIMEZONE.with_ymd_and_hms(2026, 3, 29, 3, 30, 0).unwrap().with_timezone(&chrono::Utc));
        assert_eq!(split_by_hour(start, end), [(6, 1, 30 * 60), (6, 3, 30 * 60)]);
    }

    #[tokio::test]
    async fn the_heatmap_sums_playtime_by_weekday_and_paris_hour() {
        let (db, dir) = temp_db().await;
        play(&db, "g1", "u1", paris(5, 23, 30), paris(6, 0, 45)).await;
        play(&db, "g1", "u2", paris(5, 23, 0), paris(5, 23, 10)).await;
        // Le samedi suivant, même heure : s'ajoute à la même case.
        play(&db, "g1", "u2", paris(12, 23, 0), paris(12, 23, 20)).await;
        // Masqué à la personne qui regarde, autre serveur, hors période : absents.
        play(&db, "g1", "u3", paris(5, 23, 0), paris(5, 23, 59)).await;
        play(&db, "g2", "u1", paris(5, 23, 0), paris(5, 23, 59)).await;
        play(&db, "g1", "u1", paris(1, 23, 0), paris(1, 23, 59)).await;

        let skip = HashSet::from(["u3".to_owned()]);
        let cells = heatmap(&db, "g1", paris(4, 0, 0), paris(13, 0, 0), &skip).await.unwrap();
        assert_eq!(cells.len(), 7 * 24, "grille complète");
        let cell = |weekday: u8, hour: u8| cells.iter().find(|c| c.weekday == weekday && c.hour == hour).unwrap();
        assert_eq!(cell(5, 23), &HeatCell { weekday: 5, hour: 23, seconds: 1800 + 600 + 1200, players: 2 });
        assert_eq!(cell(6, 0), &HeatCell { weekday: 6, hour: 0, seconds: 2700, players: 1 });
        assert_eq!(cells.iter().map(|c| c.seconds).sum::<i64>(), 1800 + 600 + 1200 + 2700);
        assert_eq!(cells[0], HeatCell { weekday: 0, hour: 0, seconds: 0, players: 0 }, "lundi 0 h d'abord");

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn the_last_session_of_each_member() {
        let (db, dir) = temp_db().await;
        play(&db, "g1", "u1", paris(1, 20, 0), paris(1, 21, 0)).await;
        play(&db, "g1", "u1", paris(3, 20, 0), paris(3, 22, 0)).await;
        play(&db, "g1", "u2", paris(2, 9, 0), paris(2, 9, 30)).await;
        play(&db, "g2", "u1", paris(9, 9, 0), paris(9, 9, 30)).await;
        // Session en cours : son dernier passage.
        observe_linked(&db, "g1", "u3", &State::InGame, paris(4, 18, 0)).await.unwrap();
        observe_linked(&db, "g1", "u3", &State::InGame, paris(4, 18, 5)).await.unwrap();

        let last = last_sessions(&db, "g1").await.unwrap();
        assert_eq!(
            last,
            HashMap::from([
                ("u1".to_owned(), paris(3, 22, 0)),
                ("u2".to_owned(), paris(2, 9, 30)),
                ("u3".to_owned(), paris(4, 18, 5)),
            ])
        );
        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("steam-stats-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    /// Session de jeu de `user` entre deux instants.
    async fn play(db: &SqlitePool, guild: &str, user: &str, from: DbTime, to: DbTime) {
        observe_linked(db, guild, user, &State::InGame, from).await.unwrap();
        observe_linked(db, guild, user, &State::Offline, to).await.unwrap();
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
