//! Réglages des ops par serveur Discord (`OpConfig`) : salon du panneau (où
//! chaque op est publiée) et catégorie des vocaux d'op.

use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

#[derive(Clone, Debug, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct OpConfig {
    #[sqlx(rename = "channelId")]
    pub channel_id: Option<String>,
    #[sqlx(rename = "panelMessageId")]
    pub panel_message_id: Option<String>,
    #[sqlx(rename = "voiceCategoryId")]
    pub voice_category_id: Option<String>,
}

pub async fn get(db: &SqlitePool, guild: &str) -> Result<OpConfig> {
    Ok(sqlx::query_as(r#"SELECT "channelId", "panelMessageId", "voiceCategoryId" FROM "OpConfig" WHERE "guildId" = ?"#)
        .bind(guild)
        .fetch_optional(db)
        .await?
        .unwrap_or_default())
}

/// Changements demandés : `None` laisse le réglage tel quel.
#[derive(Clone, Debug, Default)]
pub struct Changes {
    pub channel_id: Option<String>,
    pub voice_category_id: Option<String>,
}

/// Applique les changements. Un nouveau salon oublie l'ancien panneau.
pub async fn update(db: &SqlitePool, guild: &str, changes: &Changes, now: DbTime) -> Result<OpConfig> {
    sqlx::query(
        r#"INSERT INTO "OpConfig" ("guildId", "channelId", "voiceCategoryId", "updatedAt") VALUES (?1, ?2, ?3, ?4)
           ON CONFLICT ("guildId") DO UPDATE SET
               "panelMessageId" = CASE WHEN ?2 IS NOT NULL AND ?2 IS NOT "OpConfig"."channelId"
                                       THEN NULL ELSE "OpConfig"."panelMessageId" END,
               "channelId" = COALESCE(?2, "OpConfig"."channelId"),
               "voiceCategoryId" = COALESCE(?3, "OpConfig"."voiceCategoryId"),
               "updatedAt" = ?4"#,
    )
    .bind(guild)
    .bind(&changes.channel_id)
    .bind(&changes.voice_category_id)
    .bind(now)
    .execute(db)
    .await?;
    get(db, guild).await
}

pub async fn set_panel_message(db: &SqlitePool, guild: &str, message_id: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "OpConfig" SET "panelMessageId" = ? WHERE "guildId" = ?"#)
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
        let dir = std::env::temp_dir().join(format!("ops-config-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        assert_eq!(get(&db, "g1").await.unwrap(), OpConfig::default());
        let set = |channel: Option<&str>, category: Option<&str>| Changes {
            channel_id: channel.map(str::to_owned),
            voice_category_id: category.map(str::to_owned),
        };
        update(&db, "g1", &set(Some("10"), None), DbTime::now()).await.unwrap();
        set_panel_message(&db, "g1", "99").await.unwrap();
        let kept = update(&db, "g1", &set(None, Some("20")), DbTime::now()).await.unwrap();
        assert_eq!(kept.panel_message_id.as_deref(), Some("99"));
        assert_eq!(kept.voice_category_id.as_deref(), Some("20"));
        let moved = update(&db, "g1", &set(Some("11"), None), DbTime::now()).await.unwrap();
        assert_eq!((moved.channel_id.as_deref(), moved.panel_message_id), (Some("11"), None));
        assert_eq!(get(&db, "g2").await.unwrap(), OpConfig::default());
        std::fs::remove_dir_all(dir).ok();
    }
}
