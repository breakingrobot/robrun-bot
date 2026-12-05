//! Réglages des minuteurs par serveur Discord (`TimerConfig`) : salon du
//! tableau du clan. Les durées de référence sont dans `TimerSetting`
//! (`service::durations`).

use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

#[derive(Clone, Debug, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct TimerConfig {
    #[sqlx(rename = "channelId")]
    pub channel_id: Option<String>,
    #[sqlx(rename = "panelMessageId")]
    pub panel_message_id: Option<String>,
}

pub async fn get(db: &SqlitePool, guild: &str) -> Result<TimerConfig> {
    Ok(sqlx::query_as(r#"SELECT "channelId", "panelMessageId" FROM "TimerConfig" WHERE "guildId" = ?"#)
        .bind(guild)
        .fetch_optional(db)
        .await?
        .unwrap_or_default())
}

/// Règle le salon du tableau. Un nouveau salon oublie l'ancien panneau.
pub async fn set_channel(db: &SqlitePool, guild: &str, channel_id: &str, now: DbTime) -> Result<TimerConfig> {
    sqlx::query(
        r#"INSERT INTO "TimerConfig" ("guildId", "channelId", "updatedAt") VALUES (?1, ?2, ?3)
           ON CONFLICT ("guildId") DO UPDATE SET
               "panelMessageId" = CASE WHEN ?2 IS NOT "TimerConfig"."channelId"
                                       THEN NULL ELSE "TimerConfig"."panelMessageId" END,
               "channelId" = ?2,
               "updatedAt" = ?3"#,
    )
    .bind(guild)
    .bind(channel_id)
    .bind(now)
    .execute(db)
    .await?;
    get(db, guild).await
}

pub async fn set_panel_message(db: &SqlitePool, guild: &str, message_id: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "TimerConfig" SET "panelMessageId" = ? WHERE "guildId" = ?"#)
        .bind(message_id)
        .bind(guild)
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_new_channel_forgets_the_old_panel() {
        let dir = std::env::temp_dir().join(format!("minuteurs-config-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        assert_eq!(get(&db, "g1").await.unwrap(), TimerConfig::default());
        set_channel(&db, "g1", "10", DbTime::now()).await.unwrap();
        set_panel_message(&db, "g1", "99").await.unwrap();
        let same = set_channel(&db, "g1", "10", DbTime::now()).await.unwrap();
        assert_eq!(same.panel_message_id.as_deref(), Some("99"));
        let moved = set_channel(&db, "g1", "11", DbTime::now()).await.unwrap();
        assert_eq!((moved.channel_id.as_deref(), moved.panel_message_id), (Some("11"), None));
        assert_eq!(get(&db, "g2").await.unwrap(), TimerConfig::default());
        std::fs::remove_dir_all(dir).ok();
    }
}
