//! Temps de jeu total relevé sur Steam (`GetOwnedGames`) : une fois par jour
//! et par membre lié du clan, le dernier relevé est gardé (total, 2 dernières
//! semaines, détails de jeu privés). Il complète le temps mesuré par le bot,
//! qui reste la source des cycles, des jours et de la carte de chaleur.

use super::api::{self, Owned};
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;
use std::collections::{HashMap, HashSet};

/// Un membre est relevé de nouveau passé ce délai.
pub const EVERY: jiff::SignedDuration = jiff::SignedDuration::from_hours(24);
/// Un compte en échec est retenté passé ce délai, après les autres.
pub const RETRY: jiff::SignedDuration = jiff::SignedDuration::from_hours(1);
/// Plafond des minutes enregistrées (19 ans de jeu) : une valeur absurde de
/// Steam ne déborde ni du classement ni de l'affichage.
pub const MAX_MINUTES: i64 = 10_000_000;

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
    WHERE p."guildId" = ?1 AND (?2 IS NULL OR p."userId" = ?2) AND p."checkedAt" IS NOT NULL"#;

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

/// Enregistre ce que Steam renvoie pour `steam_id` et dit si ce qui s'affiche
/// a changé (total, 2 semaines, détails privés) : sinon, rien à publier. Rien
/// n'est écrit si le membre n'est plus lié à ce compte (délié, parti ou changé
/// de compte pendant l'appel) : la vérification et l'écriture forment une
/// seule requête.
pub async fn record(
    db: &SqlitePool,
    guild: &str,
    user: &str,
    steam_id: &str,
    owned: Owned,
    now: DbTime,
) -> Result<bool> {
    let bounded = |minutes: i64| Some(minutes.clamp(0, MAX_MINUTES));
    let (total, recent, private) = match owned {
        Owned::Played { total_minutes, recent_minutes } => (bounded(total_minutes), bounded(recent_minutes), false),
        Owned::Absent => (Some(0), Some(0), false),
        Owned::Private => (None, None, true),
    };
    let before = reading(db, guild, user).await?.map(|r| (r.total_minutes, r.recent_minutes, r.private));
    let written = sqlx::query(
        r#"INSERT INTO "SteamPlaytime" ("guildId", "userId", "steamId", "totalMinutes", "recentMinutes", "private",
                                        "checkedAt", "failedAt")
           SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL FROM "SteamLink"
           WHERE "guildId" = ?1 AND "userId" = ?2 AND "steamId" = ?3
           ON CONFLICT ("guildId", "userId") DO UPDATE SET
               "steamId" = excluded."steamId", "totalMinutes" = excluded."totalMinutes",
               "recentMinutes" = excluded."recentMinutes", "private" = excluded."private",
               "checkedAt" = excluded."checkedAt", "failedAt" = NULL"#,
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
    Ok(written.rows_affected() > 0 && before != Some((total, recent, private)))
}

/// Note l'échec du relevé de `steam_id` (réponse illisible, erreur de Steam) :
/// le compte passe en fin de file. Le relevé précédent du même compte est
/// gardé ; celui d'un ancien compte est effacé. Comme [`record`], rien n'est
/// écrit si le membre n'est plus lié à ce compte.
pub async fn record_failure(db: &SqlitePool, guild: &str, user: &str, steam_id: &str, now: DbTime) -> Result<bool> {
    // Dans un UPDATE, chaque expression lit la ligne d'avant : « même compte » se
    // juge sur l'ancien "steamId".
    let written = sqlx::query(
        r#"INSERT INTO "SteamPlaytime" ("guildId", "userId", "steamId", "failedAt")
           SELECT ?1, ?2, ?3, ?4 FROM "SteamLink" WHERE "guildId" = ?1 AND "userId" = ?2 AND "steamId" = ?3
           ON CONFLICT ("guildId", "userId") DO UPDATE SET
               "totalMinutes" = CASE WHEN "steamId" = excluded."steamId" THEN "totalMinutes" END,
               "recentMinutes" = CASE WHEN "steamId" = excluded."steamId" THEN "recentMinutes" END,
               "private" = CASE WHEN "steamId" = excluded."steamId" THEN "private" ELSE 0 END,
               "checkedAt" = CASE WHEN "steamId" = excluded."steamId" THEN "checkedAt" END,
               "steamId" = excluded."steamId", "failedAt" = excluded."failedAt""#,
    )
    .bind(guild)
    .bind(user)
    .bind(steam_id)
    .bind(now)
    .execute(db)
    .await?;
    Ok(written.rows_affected() > 0)
}

/// Membres liés à relever avec leur SteamID64 : jamais tentés pour ce compte
/// d'abord, puis par date de dernière tentative. Un relevé réussi revient
/// après [`EVERY`], un échec après [`RETRY`] : derrière les plus anciens, il
/// ne bloque pas la file.
pub async fn due(db: &SqlitePool, guild: &str, now: DbTime) -> Result<Vec<(String, String)>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        r#"SELECT l."userId", l."steamId" FROM "SteamLink" l
           LEFT JOIN "SteamPlaytime" p
               ON p."guildId" = l."guildId" AND p."userId" = l."userId" AND p."steamId" = l."steamId"
           WHERE l."guildId" = ?1
             AND (p."userId" IS NULL OR p."failedAt" <= ?3 OR (p."failedAt" IS NULL AND p."checkedAt" <= ?2))
           ORDER BY p."userId" IS NOT NULL, COALESCE(p."failedAt", p."checkedAt"), l."userId""#,
    )
    .bind(guild)
    .bind(DbTime(now.0 - EVERY))
    .bind(DbTime(now.0 - RETRY))
    .fetch_all(db)
    .await?;
    Ok(rows)
}

/// Bilan d'un passage sur un serveur.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Pass {
    /// Comptes demandés à Steam (à retrancher de la place du passage).
    pub asked: usize,
    /// Un relevé a changé ce qui s'affiche : le site est prévenu.
    pub changed: bool,
    /// Steam refuse la clé ou limite les appels : le passage s'arrête là.
    pub halted: bool,
}

/// Relève au plus `room` membres du clan à relever (voir [`due`]) avec
/// `fetch` (l'appel à Steam, remplaçable en test). Un compte en échec est
/// tracé et passe en fin de file sans arrêter les suivants ; seul un refus de
/// la clé ou une limite d'appels ([`api::refused`]) arrête le passage.
pub async fn read_due<F, Fut>(
    db: &SqlitePool,
    guild: &str,
    clan: &HashSet<String>,
    room: usize,
    now: DbTime,
    mut fetch: F,
) -> Result<Pass>
where
    F: FnMut(String) -> Fut,
    Fut: std::future::Future<Output = Result<Owned>>,
{
    let mut pass = Pass::default();
    for (user, steam_id) in pick(due(db, guild, now).await?, clan, room) {
        pass.asked += 1;
        match fetch(steam_id.clone()).await {
            Ok(owned) => pass.changed |= record(db, guild, &user, &steam_id, owned, now).await?,
            Err(error) if api::refused(&error) => {
                pass.halted = true;
                break;
            }
            Err(error) => {
                tracing::warn!(?error, %guild, %user, "relevé du temps de jeu Steam d'un compte : retenté plus tard");
                record_failure(db, guild, &user, &steam_id, now).await?;
            }
        }
    }
    Ok(pass)
}

/// Garde, dans l'ordre, les membres du clan, au plus `room`.
pub fn pick(due: Vec<(String, String)>, clan: &HashSet<String>, room: usize) -> Vec<(String, String)> {
    due.into_iter().filter(|(user, _)| clan.contains(user)).take(room).collect()
}

/// Champs « Temps total Steam » et « 2 dernières semaines (Steam) » de
/// `/steam profil` ; détails de jeu privés : l'état, et la marche à suivre
/// sur sa propre fiche (`own`).
pub fn fields(reading: Option<&Reading>, profile_url: &str, own: bool) -> Vec<(String, String)> {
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
        _ if own => vec![(
            TOTAL.to_owned(),
            format!("🔒 Détails de jeu privés sur Steam.\n{}", super::dm::privacy_steps(profile_url)),
        )],
        _ => vec![(TOTAL.to_owned(), "🔒 Détails de jeu privés sur Steam.".to_owned())],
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

    #[tokio::test]
    async fn only_a_visible_change_is_reported() {
        let (db, dir) = temp_db().await;
        link(&db, "g1", "u1", STEAM_A).await;
        assert!(record(&db, "g1", "u1", STEAM_A, PLAYED, at(0)).await.unwrap(), "premier relevé");
        assert!(!record(&db, "g1", "u1", STEAM_A, PLAYED, at(24)).await.unwrap(), "mêmes chiffres : rien à publier");
        assert_eq!(reading(&db, "g1", "u1").await.unwrap().unwrap().checked_at, at(24), "la date suit");
        let recent = Owned::Played { total_minutes: 1234, recent_minutes: 0 };
        assert!(record(&db, "g1", "u1", STEAM_A, recent, at(48)).await.unwrap(), "2 semaines changées");
        assert!(record(&db, "g1", "u1", STEAM_A, Owned::Private, at(72)).await.unwrap(), "devenu privé");
        assert!(!record(&db, "g1", "u1", STEAM_A, Owned::Private, at(96)).await.unwrap(), "toujours privé");

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn minutes_are_bounded_when_recorded() {
        let (db, dir) = temp_db().await;
        link(&db, "g1", "u1", STEAM_A).await;
        let absurd = Owned::Played { total_minutes: i64::MAX, recent_minutes: -5 };
        record(&db, "g1", "u1", STEAM_A, absurd, at(0)).await.unwrap();
        let found = reading(&db, "g1", "u1").await.unwrap().unwrap();
        assert_eq!((found.total_minutes, found.recent_minutes), (Some(MAX_MINUTES), Some(0)));

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_failed_account_goes_to_the_end_of_the_queue() {
        let (db, dir) = temp_db().await;
        link(&db, "g1", "jamais", STEAM_A).await;
        link(&db, "g1", "hier", STEAM_B).await;
        link(&db, "g1", "echec", "76561198000000003").await;
        record(&db, "g1", "hier", STEAM_B, PLAYED, at(-25)).await.unwrap();
        // Pas lié : rien n'est écrit.
        assert!(!record_failure(&db, "g1", "inconnu", STEAM_A, at(0)).await.unwrap());

        assert!(record_failure(&db, "g1", "echec", "76561198000000003", at(0)).await.unwrap());
        let users = |due: Vec<(String, String)>| due.into_iter().map(|(user, _)| user).collect::<Vec<_>>();
        assert_eq!(users(due(&db, "g1", at(0)).await.unwrap()), ["jamais", "hier"], "pas retenté tout de suite");
        assert_eq!(reading(&db, "g1", "echec").await.unwrap(), None, "un échec n'est pas un relevé");
        assert_eq!(
            users(due(&db, "g1", at(2)).await.unwrap()),
            ["jamais", "hier", "echec"],
            "retenté plus tard, en fin de file"
        );

        // Un échec garde le relevé précédent du même compte.
        assert!(record_failure(&db, "g1", "hier", STEAM_B, at(1)).await.unwrap());
        assert_eq!(reading(&db, "g1", "hier").await.unwrap().unwrap().checked_at, at(-25));
        assert_eq!(users(due(&db, "g1", at(2)).await.unwrap()), ["jamais", "echec", "hier"], "dernier échec derrière");
        // Un relevé réussi efface l'échec : prochain passage dans un jour.
        record(&db, "g1", "echec", "76561198000000003", PLAYED, at(3)).await.unwrap();
        assert_eq!(users(due(&db, "g1", at(5)).await.unwrap()), ["jamais", "hier"]);

        // Un échec sur un nouveau compte efface le relevé de l'ancien.
        record(&db, "g1", "jamais", STEAM_A, PLAYED, at(0)).await.unwrap();
        link(&db, "g1", "jamais", "76561198000000009").await;
        record_failure(&db, "g1", "jamais", "76561198000000009", at(1)).await.unwrap();
        link(&db, "g1", "jamais", STEAM_A).await;
        assert_eq!(reading(&db, "g1", "jamais").await.unwrap(), None);

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_failing_account_does_not_stop_the_next_ones() {
        let (db, dir) = temp_db().await;
        let clan: HashSet<String> = (1..=7).map(|n| format!("m{n}")).collect();
        for n in 1..=7 {
            link(&db, "g1", &format!("m{n}"), &format!("7656119800000000{n}")).await;
        }
        link(&db, "g1", "parti", "76561198000000099").await;
        let asked = std::sync::Mutex::new(Vec::new());
        let fetch = |steam_id: String| {
            asked.lock().unwrap().push(steam_id.clone());
            async move {
                if steam_id.ends_with('1') {
                    anyhow::bail!("réponse de Steam illisible")
                }
                Ok(PLAYED)
            }
        };
        let pass = read_due(&db, "g1", &clan, 5, at(0), fetch).await.unwrap();
        assert_eq!(pass, Pass { asked: 5, changed: true, halted: false });
        assert_eq!(asked.lock().unwrap().len(), 5, "au plus 5 comptes par passage, membres du clan seulement");
        assert_eq!(reading(&db, "g1", "m1").await.unwrap(), None);
        assert!(reading(&db, "g1", "m2").await.unwrap().is_some(), "le compte en échec n'arrête pas les suivants");
        assert!(reading(&db, "g1", "m5").await.unwrap().is_some());
        let next: Vec<String> = due(&db, "g1", at(2)).await.unwrap().into_iter().map(|(user, _)| user).collect();
        assert_eq!(next, ["m6", "m7", "parti", "m1"], "le compte en échec passe en fin de file");

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_refused_key_stops_the_pass_without_blaming_the_account() {
        let (db, dir) = temp_db().await;
        let clan: HashSet<String> = ["m1", "m2", "m3"].iter().map(|u| (*u).to_owned()).collect();
        for (n, user) in ["m1", "m2", "m3"].iter().enumerate() {
            link(&db, "g1", user, &format!("7656119800000000{}", n + 1)).await;
        }
        let asked = std::sync::Mutex::new(0);
        let fetch = |steam_id: String| {
            *asked.lock().unwrap() += 1;
            async move {
                if steam_id.ends_with('2') {
                    return Err(anyhow::Error::new(api::Refused));
                }
                Ok(PLAYED)
            }
        };
        let pass = read_due(&db, "g1", &clan, 5, at(0), fetch).await.unwrap();
        assert_eq!(pass, Pass { asked: 2, changed: true, halted: true });
        assert_eq!(*asked.lock().unwrap(), 2, "plus aucun appel après le refus");
        let next: Vec<String> = due(&db, "g1", at(0)).await.unwrap().into_iter().map(|(user, _)| user).collect();
        assert_eq!(next, ["m2", "m3"], "le compte n'y est pour rien : toujours en tête");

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
        let played = fields(Some(&read(Some(1234), Some(56), false)), url, false);
        assert_eq!(
            played,
            [
                ("Temps total Steam".to_owned(), "20 h 34 min".to_owned()),
                ("2 dernières semaines (Steam)".to_owned(), "56 min".to_owned()),
            ]
        );
        let private = fields(Some(&read(None, None, true)), url, true);
        assert_eq!(private.len(), 1);
        assert_eq!(private[0].0, "Temps total Steam");
        assert!(private[0].1.starts_with("🔒 Détails de jeu privés sur Steam"), "{}", private[0].1);
        assert!(private[0].1.contains("**Détails du jeu** sur **Public**"), "marche à suivre : {}", private[0].1);
        assert!(private[0].1.contains(url));
        let never = fields(None, url, false);
        assert_eq!(never, [("Temps total Steam".to_owned(), "Pas encore relevé (une fois par jour).".to_owned())]);
        // La fiche d'un autre : l'état seulement, la marche à suivre est pour le titulaire.
        let other = fields(Some(&read(None, None, true)), url, false);
        assert_eq!(other, [("Temps total Steam".to_owned(), "🔒 Détails de jeu privés sur Steam.".to_owned())]);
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
