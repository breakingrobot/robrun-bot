//! Réglages des cibles de raid par serveur Discord (`CibleConfig`) : salon
//! forum des fiches.

use crate::modules::{
    status::{ModuleStatus, module, required_ref},
    status_lot1::Probe,
};
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

#[derive(Clone, Debug, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct CibleConfig {
    #[sqlx(rename = "forumId")]
    pub forum_id: Option<String>,
    #[sqlx(rename = "panelThreadId")]
    pub panel_thread_id: Option<String>,
}

pub async fn get(db: &SqlitePool, guild: &str) -> Result<CibleConfig> {
    Ok(sqlx::query_as(r#"SELECT "forumId", "panelThreadId" FROM "CibleConfig" WHERE "guildId" = ?"#)
        .bind(guild)
        .fetch_optional(db)
        .await?
        .unwrap_or_default())
}

/// Règle le salon forum des fiches. Un nouveau forum oublie l'ancien panneau.
pub async fn set_forum(db: &SqlitePool, guild: &str, forum: &str, now: DbTime) -> Result<CibleConfig> {
    sqlx::query(
        r#"INSERT INTO "CibleConfig" ("guildId", "forumId", "updatedAt") VALUES (?, ?, ?)
           ON CONFLICT ("guildId") DO UPDATE SET
               "panelThreadId" = CASE WHEN excluded."forumId" IS NOT "CibleConfig"."forumId" THEN NULL
                                      ELSE "CibleConfig"."panelThreadId" END,
               "forumId" = excluded."forumId", "updatedAt" = excluded."updatedAt""#,
    )
    .bind(guild)
    .bind(forum)
    .bind(now)
    .execute(db)
    .await?;
    get(db, guild).await
}

pub async fn set_panel_thread(db: &SqlitePool, guild: &str, thread: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "CibleConfig" SET "panelThreadId" = ? WHERE "guildId" = ?"#)
        .bind(thread)
        .bind(guild)
        .execute(db)
        .await?;
    Ok(())
}

/// État pour `/config etat` et le site (voir `status_lot2`).
pub fn status(config: &CibleConfig, channel: Probe) -> ModuleStatus {
    module(
        "cibles",
        "Cibles de raid",
        true,
        vec![required_ref(
            "Forum des cibles",
            channel(config.forum_id.as_deref()),
            "Sans lui, pas de fiche par cible sur Discord : seulement le site.",
            "/config cibles forum:#…",
        )],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_forum_is_set_per_server() {
        let dir = std::env::temp_dir().join(format!("cibles-config-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        assert_eq!(get(&db, "g1").await.unwrap(), CibleConfig::default());
        set_forum(&db, "g1", "10", DbTime::now()).await.unwrap();
        set_panel_thread(&db, "g1", "99").await.unwrap();
        let same = set_forum(&db, "g1", "10", DbTime::now()).await.unwrap();
        assert_eq!(same.panel_thread_id.as_deref(), Some("99"));
        let moved = set_forum(&db, "g1", "11", DbTime::now()).await.unwrap();
        assert_eq!((moved.forum_id.as_deref(), moved.panel_thread_id), (Some("11"), None), "nouveau panneau");
        assert_eq!(get(&db, "g2").await.unwrap(), CibleConfig::default());
        std::fs::remove_dir_all(dir).ok();
    }
}
