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
    /// Retire la catégorie des vocaux : plus de vocal d'op.
    pub clear_voice: bool,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.channel_id.is_none() && self.voice_category_id.is_none() && !self.clear_voice
    }
}

/// Applique les changements. Un nouveau salon oublie l'ancien panneau.
pub async fn update(db: &SqlitePool, guild: &str, changes: &Changes, now: DbTime) -> Result<OpConfig> {
    sqlx::query(
        r#"INSERT INTO "OpConfig" ("guildId", "channelId", "voiceCategoryId", "updatedAt") VALUES (?1, ?2, ?3, ?4)
           ON CONFLICT ("guildId") DO UPDATE SET
               "panelMessageId" = CASE WHEN ?2 IS NOT NULL AND ?2 IS NOT "OpConfig"."channelId"
                                       THEN NULL ELSE "OpConfig"."panelMessageId" END,
               "channelId" = COALESCE(?2, "OpConfig"."channelId"),
               "voiceCategoryId" = CASE WHEN ?5 THEN NULL ELSE COALESCE(?3, "OpConfig"."voiceCategoryId") END,
               "updatedAt" = ?4"#,
    )
    .bind(guild)
    .bind(&changes.channel_id)
    .bind(&changes.voice_category_id)
    .bind(now)
    .bind(changes.clear_voice)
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
            clear_voice: false,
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

    #[tokio::test]
    async fn the_voice_category_can_be_removed_without_touching_the_channel() {
        let dir = std::env::temp_dir().join(format!("ops-config-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        let both = Changes {
            channel_id: Some("10".to_owned()),
            voice_category_id: Some("20".to_owned()),
            ..Changes::default()
        };
        update(&db, "g1", &both, DbTime::now()).await.unwrap();
        set_panel_message(&db, "g1", "99").await.unwrap();
        let cleared =
            update(&db, "g1", &Changes { clear_voice: true, ..Changes::default() }, DbTime::now()).await.unwrap();
        assert_eq!(cleared.voice_category_id, None);
        assert_eq!((cleared.channel_id.as_deref(), cleared.panel_message_id.as_deref()), (Some("10"), Some("99")));
        std::fs::remove_dir_all(dir).ok();
    }
}
