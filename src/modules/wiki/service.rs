//! Base des données du wiki : cibles lues et état de la synchronisation.
//! Tables **globales** (sans `"guildId"`) : le wiki est le même pour tous les
//! serveurs, et ces tables ne contiennent rien de propre à un clan.

use super::{Kind, Target, homonyms};
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

/// Enregistre (ou remplace) la dernière version valide d'une cible.
pub async fn save_target(db: &SqlitePool, target: &Target, now: DbTime) -> Result<()> {
    sqlx::query(
        r#"INSERT INTO "WikiTarget" ("slug", "kind", "name", "url", "data", "checkedOn", "gameVersion", "fetchedAt")
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
           ON CONFLICT ("slug") DO UPDATE SET
               "kind" = ?2, "name" = ?3, "url" = ?4, "data" = ?5, "checkedOn" = ?6, "gameVersion" = ?7,
               "fetchedAt" = ?8, "missedPasses" = 0"#,
    )
    .bind(&target.slug)
    .bind(target.kind.code())
    .bind(&target.name)
    .bind(&target.url)
    .bind(serde_json::to_string(target)?)
    .bind(&target.checked_on)
    .bind(&target.game_version)
    .bind(now)
    .execute(db)
    .await?;
    Ok(())
}

/// Lit une ligne ; une ligne illisible (format changé) est écartée et tracée.
fn decode(slug: &str, data: &str) -> Option<Target> {
    match serde_json::from_str(data) {
        Ok(target) => Some(target),
        Err(error) => {
            tracing::warn!(slug, %error, "wiki : cible enregistrée illisible, ignorée");
            None
        }
    }
}

/// Toutes les cibles : braquages d'abord, puis bâtiments, par nom. Les
/// homonymes d'un même quartier reçoivent leur qualificatif (« Est », « Pont »).
pub async fn targets(db: &SqlitePool) -> Result<Vec<Target>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        r#"SELECT "slug", "data" FROM "WikiTarget"
           ORDER BY CASE "kind" WHEN 'heist' THEN 0 ELSE 1 END, "name" COLLATE NOCASE, "slug""#,
    )
    .fetch_all(db)
    .await?;
    let mut targets: Vec<Target> = rows.iter().filter_map(|(slug, data)| decode(slug, data)).collect();
    homonyms::qualify(&mut targets);
    Ok(targets)
}

/// Une cible, qualifiée parmi toutes (son qualificatif dépend de ses homonymes).
pub async fn target(db: &SqlitePool, slug: &str) -> Result<Option<Target>> {
    let slug = slug.trim();
    Ok(targets(db).await?.into_iter().find(|target| target.slug == slug))
}

/// Note un passage complet : les cibles vues repartent de zéro, les autres
/// manquent une fois de plus. Rend celles qui ont manqué `threshold` passages
/// de suite (à retirer si la baisse reste raisonnable).
pub async fn note_absences(db: &SqlitePool, seen: &[String], threshold: i64) -> Result<Vec<String>> {
    let rows: Vec<(String, i64)> =
        sqlx::query_as(r#"SELECT "slug", "missedPasses" FROM "WikiTarget""#).fetch_all(db).await?;
    let mut gone = Vec::new();
    for (slug, missed) in rows {
        let missed = if seen.contains(&slug) { 0 } else { missed.saturating_add(1) };
        sqlx::query(r#"UPDATE "WikiTarget" SET "missedPasses" = ? WHERE "slug" = ?"#)
            .bind(missed)
            .bind(&slug)
            .execute(db)
            .await?;
        if missed >= threshold {
            gone.push(slug);
        }
    }
    Ok(gone)
}

/// Retire des cibles ; rend le nombre effacé.
pub async fn remove(db: &SqlitePool, slugs: &[String]) -> Result<u64> {
    let mut removed = 0;
    for slug in slugs {
        removed +=
            sqlx::query(r#"DELETE FROM "WikiTarget" WHERE "slug" = ?"#).bind(slug).execute(db).await?.rows_affected();
    }
    Ok(removed)
}

/// Version du jeu la plus récente annoncée par une page : les pages des
/// bâtiments ne la donnent pas, celle des braquages vaut pour tout le wiki.
pub fn site_version(targets: &[Target]) -> Option<String> {
    targets
        .iter()
        .filter(|target| target.kind == Kind::Heist)
        .filter_map(|target| target.game_version.clone())
        .max_by(|a, b| compare_versions(a, b))
}

/// Compare « 0.10.0 » et « 0.9.1 » nombre par nombre.
fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let parts = |v: &str| v.split('.').map(|n| n.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    parts(a).cmp(&parts(b))
}

/// État de la synchronisation.
#[derive(Clone, Debug, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct SyncState {
    #[sqlx(rename = "lastAttemptAt")]
    pub last_attempt_at: Option<DbTime>,
    /// Dernière lecture réussie des deux index : c'est elle qui dit si le wiki se lit encore.
    #[sqlx(rename = "lastIndexAt")]
    pub last_index_at: Option<DbTime>,
    #[sqlx(rename = "lastError")]
    pub last_error: Option<String>,
    #[sqlx(rename = "pagesRead")]
    pub pages_read: i64,
    #[sqlx(rename = "pagesFailed")]
    pub pages_failed: i64,
}

pub async fn sync_state(db: &SqlitePool) -> Result<SyncState> {
    Ok(sqlx::query_as(
        r#"SELECT "lastAttemptAt", "lastIndexAt", "lastError", "pagesRead", "pagesFailed"
           FROM "WikiSync" WHERE "id" = 1"#,
    )
    .fetch_optional(db)
    .await?
    .unwrap_or_default())
}

/// Bilan d'un passage à noter.
#[derive(Clone, Copy, Debug)]
pub struct Pass<'a> {
    /// Les deux index ont été lus.
    pub index_read: bool,
    pub read: i64,
    pub failed: i64,
    /// Résumé court de ce qui a échoué ; `None` : rien.
    pub error: Option<&'a str>,
}

/// Note un passage : l'essai à son début `started` (le calendrier en part),
/// la lecture réussie à sa fin `ended`. Sans index lus, la dernière lecture
/// réussie reste celle d'avant.
pub async fn record_sync(db: &SqlitePool, started: DbTime, ended: DbTime, pass: &Pass<'_>) -> Result<()> {
    let index_at = pass.index_read.then_some(ended);
    sqlx::query(
        r#"INSERT INTO "WikiSync" ("id", "lastAttemptAt", "lastIndexAt", "lastError", "pagesRead", "pagesFailed")
           VALUES (1, ?1, ?2, ?3, ?4, ?5)
           ON CONFLICT ("id") DO UPDATE SET
               "lastAttemptAt" = ?1,
               "lastIndexAt" = COALESCE(?2, "WikiSync"."lastIndexAt"),
               "lastError" = ?3, "pagesRead" = ?4, "pagesFailed" = ?5"#,
    )
    .bind(started)
    .bind(index_at)
    .bind(pass.error)
    .bind(pass.read)
    .bind(pass.failed)
    .execute(db)
    .await?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::modules::wiki::tests::{door, target as sample};
    use crate::util::time::utc;

    pub async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("wiki-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    #[tokio::test]
    async fn targets_are_kept_whole_and_replaced_by_their_newer_version() {
        let (db, dir) = temp_db().await;
        let bank = sample("buildings/bank", Kind::Building, "Bank", vec![door("Drill", &[], &[])]);
        let heist = sample("robberies/vault", Kind::Heist, "Vault", Vec::new());
        save_target(&db, &bank, DbTime::now()).await.unwrap();
        save_target(&db, &heist, DbTime::now()).await.unwrap();
        assert_eq!(targets(&db).await.unwrap(), [heist.clone(), bank.clone()], "braquages d'abord");
        let newer = Target { name: "Big Bank".into(), ..bank.clone() };
        save_target(&db, &newer, DbTime::now()).await.unwrap();
        assert_eq!(target(&db, "buildings/bank").await.unwrap(), Some(newer));
        assert_eq!(target(&db, "buildings/none").await.unwrap(), None);

        sqlx::query(r#"UPDATE "WikiTarget" SET "data" = '{' WHERE "slug" = 'robberies/vault'"#)
            .execute(&db)
            .await
            .unwrap();
        assert_eq!(targets(&db).await.unwrap().len(), 1, "ligne illisible écartée, pas d'erreur");

        assert_eq!(remove(&db, &["buildings/bank".to_owned()]).await.unwrap(), 1);
        assert_eq!(target(&db, "buildings/bank").await.unwrap(), None);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn homonyms_read_from_the_base_carry_their_qualifier() {
        let (db, dir) = temp_db().await;
        for slug in ["buildings/city_mini_market_west", "buildings/city_mini_market_east"] {
            let store = sample(slug, Kind::Building, "Convenience Store", vec![door("Key", &[], &[])]);
            save_target(&db, &store, DbTime::now()).await.unwrap();
        }
        let labels: Vec<String> = targets(&db).await.unwrap().iter().map(Target::plain_label).collect();
        assert_eq!(labels, ["Convenience Store (Est)", "Convenience Store (Ouest)"]);
        let west = target(&db, " buildings/city_mini_market_west ").await.unwrap().unwrap();
        assert_eq!(west.plain_label(), "Convenience Store (Ouest)", "une cible seule aussi");
        let stored: (String,) =
            sqlx::query_as(r#"SELECT "data" FROM "WikiTarget" LIMIT 1"#).fetch_one(&db).await.unwrap();
        assert!(!stored.0.contains("qualifier"), "calculé, jamais enregistré");
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn absences_count_in_a_row_and_a_returning_target_starts_over() {
        let (db, dir) = temp_db().await;
        let now = DbTime::now();
        for slug in ["buildings/a", "buildings/b"] {
            save_target(&db, &sample(slug, Kind::Building, slug, vec![door("Drill", &[], &[])]), now).await.unwrap();
        }
        let only_a = ["buildings/a".to_owned()];
        assert!(note_absences(&db, &only_a, 2).await.unwrap().is_empty(), "une absence");
        assert_eq!(note_absences(&db, &only_a, 2).await.unwrap(), ["buildings/b"], "deux de suite");
        // La cible revient (relue puis enregistrée) : son compteur repart de zéro.
        save_target(&db, &sample("buildings/b", Kind::Building, "b", vec![door("Drill", &[], &[])]), now)
            .await
            .unwrap();
        assert!(note_absences(&db, &only_a, 2).await.unwrap().is_empty());
        let both = ["buildings/a".to_owned(), "buildings/b".to_owned()];
        assert!(note_absences(&db, &both, 2).await.unwrap().is_empty());
        assert!(note_absences(&db, &only_a, 2).await.unwrap().is_empty(), "vue entre-temps : remise à zéro");
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_pass_without_indexes_keeps_the_last_index_reading() {
        let (db, dir) = temp_db().await;
        assert_eq!(sync_state(&db).await.unwrap(), SyncState::default());
        let first = utc(2026, 12, 6, 4, 0, 0);
        record_sync(&db, first, first, &Pass { index_read: true, read: 28, failed: 0, error: None }).await.unwrap();
        let later = utc(2026, 12, 7, 4, 0, 0);
        let partial = Pass { index_read: true, read: 26, failed: 2, error: Some("2 page(s) illisible(s) : A, B") };
        record_sync(&db, later, later, &partial).await.unwrap();
        let state = sync_state(&db).await.unwrap();
        assert_eq!(state.last_attempt_at, Some(later));
        assert_eq!(state.last_index_at, Some(later), "index lus malgré deux pages illisibles");
        assert_eq!(state.last_error.as_deref(), Some("2 page(s) illisible(s) : A, B"));
        assert_eq!((state.pages_read, state.pages_failed), (26, 2));
        let down = Pass { index_read: false, read: 0, failed: 1, error: Some("index illisibles") };
        record_sync(&db, utc(2026, 12, 8, 4, 0, 0), utc(2026, 12, 8, 4, 0, 0), &down).await.unwrap();
        let state = sync_state(&db).await.unwrap();
        assert_eq!((state.last_index_at, state.last_error.as_deref()), (Some(later), Some("index illisibles")));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_site_version_is_the_newest_announced_by_a_heist_page() {
        let mut a = sample("robberies/a", Kind::Heist, "A", Vec::new());
        a.game_version = Some("0.9.1".into());
        let mut b = sample("robberies/b", Kind::Heist, "B", Vec::new());
        b.game_version = Some("0.10.0".into());
        let mut c = sample("buildings/c", Kind::Building, "C", Vec::new());
        c.game_version = Some("9.9.9".into());
        assert_eq!(site_version(&[a, b, c]).as_deref(), Some("0.10.0"), "bâtiments ignorés");
        assert_eq!(site_version(&[]), None);
    }
}
