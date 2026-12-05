//! Réglages des annonces par serveur Discord (`AnnonceConfig`) : salon de
//! publication et moment de son réglage.

use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

#[derive(Clone, Debug, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct AnnonceConfig {
    #[sqlx(rename = "channelId")]
    pub channel_id: Option<String>,
    #[sqlx(rename = "enabledAt")]
    pub enabled_at: Option<DbTime>,
}

pub async fn get(db: &SqlitePool, guild: &str) -> Result<AnnonceConfig> {
    Ok(sqlx::query_as(r#"SELECT "channelId", "enabledAt" FROM "AnnonceConfig" WHERE "guildId" = ?"#)
        .bind(guild)
        .fetch_optional(db)
        .await?
        .unwrap_or_default())
}

/// Serveurs dont le salon est réglé : (serveur, réglage du salon).
pub async fn enabled_everywhere(db: &SqlitePool) -> Result<Vec<(String, DbTime)>> {
    Ok(sqlx::query_as(
        r#"SELECT "guildId", "enabledAt" FROM "AnnonceConfig"
           WHERE "channelId" IS NOT NULL AND "enabledAt" IS NOT NULL"#,
    )
    .fetch_all(db)
    .await?)
}

/// Changement demandé par `/config annonces`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// Salon de publication. Un changement de salon ne republie rien.
    Channel(String),
    /// Arrête la publication ; l'historique reste.
    Stop,
}

pub async fn update(db: &SqlitePool, guild: &str, change: &Change, now: DbTime) -> Result<AnnonceConfig> {
    let channel = match change {
        Change::Channel(id) => Some(id.as_str()),
        Change::Stop => None,
    };
    sqlx::query(
        r#"INSERT INTO "AnnonceConfig" ("guildId", "channelId", "enabledAt", "updatedAt")
           VALUES (?1, ?2, CASE WHEN ?2 IS NULL THEN NULL ELSE ?3 END, ?3)
           ON CONFLICT ("guildId") DO UPDATE SET
               "enabledAt" = CASE WHEN ?2 IS NULL THEN NULL
                                  ELSE COALESCE("AnnonceConfig"."enabledAt", ?3) END,
               "channelId" = ?2,
               "updatedAt" = ?3"#,
    )
    .bind(guild)
    .bind(channel)
    .bind(now)
    .execute(db)
    .await?;
    get(db, guild).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::time::utc;

    #[tokio::test]
    async fn moving_the_channel_keeps_the_start_and_stopping_forgets_it() {
        let dir = std::env::temp_dir().join(format!("annonces-config-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        assert_eq!(get(&db, "g1").await.unwrap(), AnnonceConfig::default());
        let start = utc(2026, 12, 5, 20, 0, 0);
        let set = update(&db, "g1", &Change::Channel("10".into()), start).await.unwrap();
        assert_eq!((set.channel_id.as_deref(), set.enabled_at), (Some("10"), Some(start)));
        let moved = update(&db, "g1", &Change::Channel("11".into()), utc(2026, 12, 6, 8, 0, 0)).await.unwrap();
        assert_eq!((moved.channel_id.as_deref(), moved.enabled_at), (Some("11"), Some(start)));
        assert_eq!(enabled_everywhere(&db).await.unwrap(), vec![("g1".to_owned(), start)]);
        let stopped = update(&db, "g1", &Change::Stop, utc(2026, 12, 7, 8, 0, 0)).await.unwrap();
        assert_eq!(stopped, AnnonceConfig::default());
        assert!(enabled_everywhere(&db).await.unwrap().is_empty());
        let again = update(&db, "g1", &Change::Channel("12".into()), utc(2026, 12, 8, 8, 0, 0)).await.unwrap();
        assert_eq!(again.enabled_at, Some(utc(2026, 12, 8, 8, 0, 0)), "redémarrage : nouveau départ");
        assert_eq!(get(&db, "g2").await.unwrap(), AnnonceConfig::default());
        std::fs::remove_dir_all(dir).ok();
    }
}
