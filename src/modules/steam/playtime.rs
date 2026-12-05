//! Temps de jeu total relevé sur Steam (`GetOwnedGames`) : une fois par jour
//! et par membre lié du clan, le dernier relevé est gardé (total, 2 dernières
//! semaines, détails de jeu privés). Il complète le temps mesuré par le bot,
//! qui reste la source des cycles, des jours et de la carte de chaleur.

use super::api::Owned;
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;
use std::collections::{HashMap, HashSet};

/// Un membre est relevé de nouveau passé ce délai.
pub const EVERY: jiff::SignedDuration = jiff::SignedDuration::from_hours(24);

/// Dernier relevé Steam d'un membre, pour son compte lié actuel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    /// Minutes de jeu depuis toujours ; `None` si les détails de jeu sont privés.
    pub total_minutes: Option<i64>,
    /// Minutes de jeu sur les 2 dernières semaines ; `None` si privés.
    pub recent_minutes: Option<i64>,
    /// Les détails de jeu du profil sont privés.
    pub private: bool,
    /// Le compte est masqué aux autres membres.
    pub hidden: bool,
    pub checked_at: DbTime,
}

/// Relevé joint à la liaison : seul celui du compte lié actuel compte.
const SELECT: &str = r#"SELECT p."userId", p."totalMinutes", p."recentMinutes", p."private", l."hidden", p."checkedAt"
    FROM "SteamPlaytime" p
    JOIN "SteamLink" l ON l."guildId" = p."guildId" AND l."userId" = p."userId" AND l."steamId" = p."steamId"
    WHERE p."guildId" = ?1 AND (?2 IS NULL OR p."userId" = ?2)"#;

/// Ligne lue par [`SELECT`].
#[derive(sqlx::FromRow)]
struct Row {
    #[sqlx(rename = "userId")]
    user_id: String,
    #[sqlx(rename = "totalMinutes")]
    total_minutes: Option<i64>,
    #[sqlx(rename = "recentMinutes")]
    recent_minutes: Option<i64>,
    private: bool,
    hidden: bool,
    #[sqlx(rename = "checkedAt")]
    checked_at: DbTime,
}

async fn select(db: &SqlitePool, guild: &str, user: Option<&str>) -> Result<HashMap<String, Reading>> {
    let rows: Vec<Row> = sqlx::query_as(SELECT).bind(guild).bind(user).fetch_all(db).await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let Row { user_id, total_minutes, recent_minutes, private, hidden, checked_at } = row;
            (user_id, Reading { total_minutes, recent_minutes, private, hidden, checked_at })
        })
        .collect())
}

/// Dernier relevé d'un membre ; `None` s'il n'a jamais été relevé (ou pas pour ce compte).
pub async fn reading(db: &SqlitePool, guild: &str, user: &str) -> Result<Option<Reading>> {
    Ok(select(db, guild, Some(user)).await?.remove(user))
}

/// Derniers relevés de tous les membres liés du serveur.
pub async fn readings(db: &SqlitePool, guild: &str) -> Result<HashMap<String, Reading>> {
    select(db, guild, None).await
}

/// Enregistre ce que Steam renvoie pour `steam_id`. Rien n'est écrit si le
/// membre n'est plus lié à ce compte (délié, parti ou changé de compte pendant
/// l'appel) : la vérification et l'écriture forment une seule requête.
pub async fn record(
    db: &SqlitePool,
    guild: &str,
    user: &str,
    steam_id: &str,
    owned: Owned,
    now: DbTime,
) -> Result<bool> {
    let (total, recent, private) = match owned {
        Owned::Played { total_minutes, recent_minutes } => (Some(total_minutes), Some(recent_minutes), false),
        Owned::Absent => (Some(0), Some(0), false),
        Owned::Private => (None, None, true),
    };
    let written = sqlx::query(
        r#"INSERT INTO "SteamPlaytime" ("guildId", "userId", "steamId", "totalMinutes", "recentMinutes", "private",
                                        "checkedAt")
           SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7 FROM "SteamLink" WHERE "guildId" = ?1 AND "userId" = ?2 AND "steamId" = ?3
           ON CONFLICT ("guildId", "userId") DO UPDATE SET
               "steamId" = excluded."steamId", "totalMinutes" = excluded."totalMinutes",
               "recentMinutes" = excluded."recentMinutes", "private" = excluded."private",
               "checkedAt" = excluded."checkedAt""#,
    )
    .bind(guild)
    .bind(user)
    .bind(steam_id)
    .bind(total)
    .bind(recent)
    .bind(private)
    .bind(now)
    .execute(db)
    .await?;
    Ok(written.rows_affected() > 0)
}

/// Membres liés à relever (jamais relevés pour ce compte, ou il y a plus de
/// [`EVERY`]) avec leur SteamID64 : jamais relevés d'abord, puis les plus anciens.
pub async fn due(db: &SqlitePool, guild: &str, now: DbTime) -> Result<Vec<(String, String)>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        r#"SELECT l."userId", l."steamId" FROM "SteamLink" l
           LEFT JOIN "SteamPlaytime" p
               ON p."guildId" = l."guildId" AND p."userId" = l."userId" AND p."steamId" = l."steamId"
           WHERE l."guildId" = ? AND (p."checkedAt" IS NULL OR p."checkedAt" <= ?)
           ORDER BY p."checkedAt" IS NOT NULL, p."checkedAt", l."userId""#,
    )
    .bind(guild)
    .bind(DbTime(now.0 - EVERY))
    .fetch_all(db)
    .await?;
    Ok(rows)
}

/// Garde, dans l'ordre, les membres du clan, au plus `room`.
pub fn pick(due: Vec<(String, String)>, clan: &HashSet<String>, room: usize) -> Vec<(String, String)> {
    due.into_iter().filter(|(user, _)| clan.contains(user)).take(room).collect()
}

/// Champs « Temps total Steam » et « 2 dernières semaines (Steam) » de
/// `/steam profil` ; détails de jeu privés : la marche à suivre.
pub fn fields(reading: Option<&Reading>, profile_url: &str) -> Vec<(String, String)> {
    const TOTAL: &str = "Temps total Steam";
    let hours = |minutes: i64| crate::modules::stats::hours(minutes * 60);
    let Some(reading) = reading else {
        return vec![(TOTAL.to_owned(), "Pas encore relevé (une fois par jour).".to_owned())];
    };
    match (reading.private, reading.total_minutes) {
        (false, Some(total)) => vec![
            (TOTAL.to_owned(), hours(total)),
            ("2 dernières semaines (Steam)".to_owned(), hours(reading.recent_minutes.unwrap_or(0))),
        ],
        _ => vec![(
            TOTAL.to_owned(),
            format!("🔒 Détails de jeu privés sur Steam.\n{}", super::dm::privacy_steps(profile_url)),
        )],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::steam::service::{self, NewLink};

    const STEAM_A: &str = "76561198000000001";
    const STEAM_B: &str = "76561198000000002";

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("steam-playtime-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    fn at(hours: i64) -> DbTime {
        DbTime(crate::util::time::utc(2026, 12, 5, 12, 0, 0).0 + jiff::SignedDuration::from_hours(hours))
    }

    async fn link(db: &SqlitePool, guild: &str, user: &str, steam_id: &str) {
        let new = NewLink { guild, user, steam_id, verified: true, by: user };
        service::link(db, new).await.unwrap();
    }

    const PLAYED: Owned = Owned::Played { total_minutes: 1234, recent_minutes: 56 };

    #[tokio::test]
    async fn the_last_reading_of_a_linked_member_is_kept() {
        let (db, dir) = temp_db().await;
        link(&db, "g1", "u1", STEAM_A).await;
        assert_eq!(reading(&db, "g1", "u1").await.unwrap(), None, "jamais relevé");

        assert!(record(&db, "g1", "u1", STEAM_A, PLAYED, at(0)).await.unwrap());
        let found = reading(&db, "g1", "u1").await.unwrap().unwrap();
        assert_eq!(
            found,
            Reading {
                total_minutes: Some(1234),
                recent_minutes: Some(56),
                private: false,
                hidden: false,
                checked_at: at(0)
            }
        );
        // Jamais lancé : zéro, pas privé.
        record(&db, "g1", "u1", STEAM_A, Owned::Absent, at(24)).await.unwrap();
        let found = reading(&db, "g1", "u1").await.unwrap().unwrap();
        assert_eq!((found.total_minutes, found.recent_minutes, found.private), (Some(0), Some(0), false));
        // Détails de jeu privés : plus de chiffres, l'état « privé ».
        record(&db, "g1", "u1", STEAM_A, Owned::Private, at(48)).await.unwrap();
        let found = reading(&db, "g1", "u1").await.unwrap().unwrap();
        assert_eq!((found.total_minutes, found.recent_minutes, found.private), (None, None, true));
        assert_eq!(found.checked_at, at(48));
        // Borné au serveur.
        assert_eq!(reading(&db, "g2", "u1").await.unwrap(), None);

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn nothing_is_written_for_a_member_no_longer_linked_to_that_account() {
        let (db, dir) = temp_db().await;
        // Pas lié : rien.
        assert!(!record(&db, "g1", "u1", STEAM_A, PLAYED, at(0)).await.unwrap());
        assert_eq!(reading(&db, "g1", "u1").await.unwrap(), None);
        // Relevé de l'ancien compte arrivé après un changement de compte : ignoré.
        link(&db, "g1", "u1", STEAM_A).await;
        record(&db, "g1", "u1", STEAM_A, PLAYED, at(0)).await.unwrap();
        link(&db, "g1", "u1", STEAM_B).await;
        assert_eq!(reading(&db, "g1", "u1").await.unwrap(), None, "le relevé de l'ancien compte ne compte plus");
        assert!(!record(&db, "g1", "u1", STEAM_A, PLAYED, at(1)).await.unwrap());
        // Délié : le relevé part avec la liaison.
        record(&db, "g1", "u1", STEAM_B, PLAYED, at(2)).await.unwrap();
        assert!(service::unlink(&db, "g1", "u1").await.unwrap());
        link(&db, "g1", "u1", STEAM_B).await;
        assert_eq!(reading(&db, "g1", "u1").await.unwrap(), None, "effacé à la déliaison");

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn members_are_due_once_a_day_oldest_reading_first() {
        let (db, dir) = temp_db().await;
        link(&db, "g1", "jamais", STEAM_A).await;
        link(&db, "g1", "hier", STEAM_B).await;
        link(&db, "g1", "ce-matin", "76561198000000003").await;
        link(&db, "g2", "ailleurs", "76561198000000004").await;
        record(&db, "g1", "hier", STEAM_B, PLAYED, at(-25)).await.unwrap();
        record(&db, "g1", "ce-matin", "76561198000000003", PLAYED, at(-3)).await.unwrap();

        let due = due(&db, "g1", at(0)).await.unwrap();
        let users: Vec<&str> = due.iter().map(|(user, _)| user.as_str()).collect();
        assert_eq!(users, ["jamais", "hier"], "jamais relevé d'abord, puis le plus ancien ; borné au serveur");
        assert_eq!(due[0].1, STEAM_A);

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn only_clan_members_are_read_within_the_room_left() {
        let due: Vec<(String, String)> =
            ["a", "parti", "b", "c"].iter().map(|u| ((*u).to_owned(), format!("steam-{u}"))).collect();
        let clan: HashSet<String> = ["a", "b", "c"].iter().map(|u| (*u).to_owned()).collect();
        let picked = pick(due.clone(), &clan, 2);
        let users: Vec<&str> = picked.iter().map(|(user, _)| user.as_str()).collect();
        assert_eq!(users, ["a", "b"]);
        assert!(pick(due, &clan, 0).is_empty());
    }

    fn read(total: Option<i64>, recent: Option<i64>, private: bool) -> Reading {
        Reading { total_minutes: total, recent_minutes: recent, private, hidden: false, checked_at: at(0) }
    }

    #[test]
    fn the_profile_shows_both_steam_figures_or_how_to_open_the_details() {
        let url = "https://steamcommunity.com/profiles/76561198000000001";
        let played = fields(Some(&read(Some(1234), Some(56), false)), url);
        assert_eq!(
            played,
            [
                ("Temps total Steam".to_owned(), "20 h 34 min".to_owned()),
                ("2 dernières semaines (Steam)".to_owned(), "56 min".to_owned()),
            ]
        );
        let private = fields(Some(&read(None, None, true)), url);
        assert_eq!(private.len(), 1);
        assert_eq!(private[0].0, "Temps total Steam");
        assert!(private[0].1.starts_with("🔒 Détails de jeu privés sur Steam"), "{}", private[0].1);
        assert!(private[0].1.contains("**Détails du jeu** sur **Public**"), "marche à suivre : {}", private[0].1);
        assert!(private[0].1.contains(url));
        let never = fields(None, url);
        assert_eq!(never, [("Temps total Steam".to_owned(), "Pas encore relevé (une fois par jour).".to_owned())]);
    }

    #[tokio::test]
    async fn readings_of_a_server_follow_the_current_account() {
        let (db, dir) = temp_db().await;
        link(&db, "g1", "u1", STEAM_A).await;
        link(&db, "g1", "u2", STEAM_B).await;
        record(&db, "g1", "u1", STEAM_A, PLAYED, at(0)).await.unwrap();
        record(&db, "g1", "u2", STEAM_B, Owned::Private, at(0)).await.unwrap();
        service::set_hidden(&db, "g1", "u2", true).await.unwrap();

        let all = readings(&db, "g1").await.unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all["u1"].total_minutes, Some(1234));
        assert!(all["u2"].private && all["u2"].hidden);
        assert!(readings(&db, "g2").await.unwrap().is_empty());

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
