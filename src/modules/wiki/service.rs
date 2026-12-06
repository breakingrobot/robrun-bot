//! Base des données du wiki : cibles lues et état de la synchronisation.
//! Tables **globales** (sans `"guildId"`) : le wiki est le même pour tous les
//! serveurs, et ces tables ne contiennent rien de propre à un clan.

use super::{Kind, Target};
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
               "fetchedAt" = ?8"#,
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

/// Toutes les cibles : braquages d'abord, puis bâtiments, par nom.
pub async fn targets(db: &SqlitePool) -> Result<Vec<Target>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        r#"SELECT "slug", "data" FROM "WikiTarget"
           ORDER BY CASE "kind" WHEN 'heist' THEN 0 ELSE 1 END, "name" COLLATE NOCASE, "slug""#,
    )
    .fetch_all(db)
    .await?;
    Ok(rows.iter().filter_map(|(slug, data)| decode(slug, data)).collect())
}

pub async fn target(db: &SqlitePool, slug: &str) -> Result<Option<Target>> {
    let row: Option<(String,)> = sqlx::query_as(r#"SELECT "data" FROM "WikiTarget" WHERE "slug" = ?"#)
        .bind(slug.trim())
        .fetch_optional(db)
        .await?;
    Ok(row.and_then(|(data,)| decode(slug, &data)))
}

/// Retire les cibles absentes de `keep`. Appelé seulement après une lecture
/// complète et réussie : un échec partiel n'efface jamais rien.
pub async fn retain(db: &SqlitePool, keep: &[String]) -> Result<u64> {
    let rows: Vec<(String,)> = sqlx::query_as(r#"SELECT "slug" FROM "WikiTarget""#).fetch_all(db).await?;
    let mut removed = 0;
    for (slug,) in rows.into_iter().filter(|(slug,)| !keep.contains(slug)) {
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
    #[sqlx(rename = "lastSuccessAt")]
    pub last_success_at: Option<DbTime>,
    #[sqlx(rename = "lastError")]
    pub last_error: Option<String>,
    #[sqlx(rename = "pagesRead")]
    pub pages_read: i64,
    #[sqlx(rename = "pagesFailed")]
    pub pages_failed: i64,
}

pub async fn sync_state(db: &SqlitePool) -> Result<SyncState> {
    Ok(sqlx::query_as(
        r#"SELECT "lastAttemptAt", "lastSuccessAt", "lastError", "pagesRead", "pagesFailed"
           FROM "WikiSync" WHERE "id" = 1"#,
    )
    .fetch_optional(db)
    .await?
    .unwrap_or_default())
}

/// Note un passage : réussi sans `error` (toutes les pages lues), sinon la
/// dernière réussite reste celle d'avant.
pub async fn record_sync(db: &SqlitePool, now: DbTime, read: i64, failed: i64, error: Option<&str>) -> Result<()> {
    let success = error.is_none().then_some(now);
    sqlx::query(
        r#"INSERT INTO "WikiSync" ("id", "lastAttemptAt", "lastSuccessAt", "lastError", "pagesRead", "pagesFailed")
           VALUES (1, ?1, ?2, ?3, ?4, ?5)
           ON CONFLICT ("id") DO UPDATE SET
               "lastAttemptAt" = ?1,
               "lastSuccessAt" = COALESCE(?2, "WikiSync"."lastSuccessAt"),
               "lastError" = ?3, "pagesRead" = ?4, "pagesFailed" = ?5"#,
    )
    .bind(now)
    .bind(success)
    .bind(error)
    .bind(read)
    .bind(failed)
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

        assert_eq!(retain(&db, &["robberies/vault".to_owned()]).await.unwrap(), 1);
        assert_eq!(target(&db, "buildings/bank").await.unwrap(), None);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_failed_pass_keeps_the_last_success() {
        let (db, dir) = temp_db().await;
        assert_eq!(sync_state(&db).await.unwrap(), SyncState::default());
        let first = utc(2026, 12, 6, 4, 0, 0);
        record_sync(&db, first, 28, 0, None).await.unwrap();
        let later = utc(2026, 12, 7, 4, 0, 0);
        record_sync(&db, later, 26, 2, Some("2 pages illisibles")).await.unwrap();
        let state = sync_state(&db).await.unwrap();
        assert_eq!(state.last_attempt_at, Some(later));
        assert_eq!(state.last_success_at, Some(first), "l'échec n'efface pas la réussite");
        assert_eq!(state.last_error.as_deref(), Some("2 pages illisibles"));
        assert_eq!((state.pages_read, state.pages_failed), (26, 2));
        record_sync(&db, utc(2026, 12, 8, 4, 0, 0), 28, 0, None).await.unwrap();
        let state = sync_state(&db).await.unwrap();
        assert_eq!((state.last_success_at, state.last_error), (Some(utc(2026, 12, 8, 4, 0, 0)), None));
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
