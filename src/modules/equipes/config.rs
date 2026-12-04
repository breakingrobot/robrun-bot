//! Réglages des équipes d'un serveur : salon du panneau, catégorie des vocaux
//! d'équipe, salon des fils.

use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

#[derive(Clone, Debug, Default, PartialEq, Eq, sqlx::FromRow)]
#[sqlx(rename_all = "camelCase")]
pub struct TeamConfig {
    pub panel_channel_id: Option<String>,
    pub panel_message_id: Option<String>,
    /// `None` : pas de vocal d'équipe.
    pub voice_category_id: Option<String>,
    /// `None` : pas de fil d'équipe.
    pub thread_channel_id: Option<String>,
}

pub async fn get(db: &SqlitePool, guild: &str) -> Result<TeamConfig> {
    let found: Option<TeamConfig> = sqlx::query_as(
        r#"SELECT "panelChannelId", "panelMessageId", "voiceCategoryId", "threadChannelId"
           FROM "TeamConfig" WHERE "guildId" = ?"#,
    )
    .bind(guild)
    .fetch_optional(db)
    .await?;
    Ok(found.unwrap_or_default())
}

/// Enregistre les salons réglés. Le message du panneau est oublié si le salon
/// du panneau change : il sera republié.
pub async fn set(db: &SqlitePool, guild: &str, config: &TeamConfig) -> Result<()> {
    sqlx::query(
        r#"INSERT INTO "TeamConfig" ("guildId", "panelChannelId", "voiceCategoryId", "threadChannelId", "updatedAt")
           VALUES (?1, ?2, ?3, ?4, ?5)
           ON CONFLICT ("guildId") DO UPDATE SET
               "panelMessageId" = CASE WHEN "panelChannelId" IS excluded."panelChannelId"
                                       THEN "panelMessageId" END,
               "panelChannelId" = excluded."panelChannelId",
               "voiceCategoryId" = excluded."voiceCategoryId",
               "threadChannelId" = excluded."threadChannelId",
               "updatedAt" = excluded."updatedAt""#,
    )
    .bind(guild)
    .bind(&config.panel_channel_id)
    .bind(&config.voice_category_id)
    .bind(&config.thread_channel_id)
    .bind(DbTime::now())
    .execute(db)
    .await?;
    Ok(())
}

/// Note le message du panneau (republié ailleurs, ou pour la première fois).
pub async fn set_panel_message(db: &SqlitePool, guild: &str, message_id: Option<&str>) -> Result<()> {
    sqlx::query(r#"UPDATE "TeamConfig" SET "panelMessageId" = ? WHERE "guildId" = ?"#)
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
    async fn the_panel_message_follows_its_channel() {
        let dir = std::env::temp_dir().join(format!("equipes-config-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        assert_eq!(get(&db, "g1").await.unwrap(), TeamConfig::default());

        let config = TeamConfig {
            panel_channel_id: Some("p1".into()),
            voice_category_id: Some("cat".into()),
            ..TeamConfig::default()
        };
        set(&db, "g1", &config).await.unwrap();
        set_panel_message(&db, "g1", Some("m1")).await.unwrap();
        // Même salon du panneau : le message est gardé.
        set(&db, "g1", &TeamConfig { thread_channel_id: Some("fils".into()), ..config.clone() }).await.unwrap();
        let kept = get(&db, "g1").await.unwrap();
        assert_eq!((kept.panel_message_id.as_deref(), kept.thread_channel_id.as_deref()), (Some("m1"), Some("fils")));
        // Autre salon : le panneau sera republié.
        set(&db, "g1", &TeamConfig { panel_channel_id: Some("p2".into()), ..config }).await.unwrap();
        assert_eq!(get(&db, "g1").await.unwrap().panel_message_id, None);
        assert_eq!(get(&db, "g2").await.unwrap(), TeamConfig::default());

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
