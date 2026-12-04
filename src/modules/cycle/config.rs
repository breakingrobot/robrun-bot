//! Réglages du cycle par serveur Discord (`CycleConfig`) : salon du panneau,
//! salon d'annonce des rappels et du bilan, rôle à mentionner.

use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

#[derive(Clone, Debug, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct CycleConfig {
    #[sqlx(rename = "panelChannelId")]
    pub panel_channel_id: Option<String>,
    #[sqlx(rename = "panelMessageId")]
    pub panel_message_id: Option<String>,
    #[sqlx(rename = "announceChannelId")]
    pub announce_channel_id: Option<String>,
    #[sqlx(rename = "announceRoleId")]
    pub announce_role_id: Option<String>,
}

/// Réglages d'un serveur Discord ; rien de réglé si la ligne n'existe pas.
pub async fn get(db: &SqlitePool, guild: &str) -> Result<CycleConfig> {
    Ok(sqlx::query_as(
        r#"SELECT "panelChannelId", "panelMessageId", "announceChannelId", "announceRoleId"
           FROM "CycleConfig" WHERE "guildId" = ?"#,
    )
    .bind(guild)
    .fetch_optional(db)
    .await?
    .unwrap_or_default())
}

/// Changements demandés : `None` laisse le réglage tel quel.
#[derive(Clone, Debug, Default)]
pub struct Changes {
    pub panel_channel_id: Option<String>,
    pub announce_channel_id: Option<String>,
    pub announce_role_id: Option<String>,
}

/// Applique les changements. Un nouveau salon de panneau oublie l'ancien message.
pub async fn update(db: &SqlitePool, guild: &str, changes: &Changes, now: DbTime) -> Result<CycleConfig> {
    sqlx::query(
        r#"INSERT INTO "CycleConfig" ("guildId", "panelChannelId", "announceChannelId", "announceRoleId", "updatedAt")
           VALUES (?1, ?2, ?3, ?4, ?5)
           ON CONFLICT ("guildId") DO UPDATE SET
               "panelMessageId" = CASE WHEN ?2 IS NOT NULL AND ?2 IS NOT "CycleConfig"."panelChannelId"
                                       THEN NULL ELSE "CycleConfig"."panelMessageId" END,
               "panelChannelId" = COALESCE(?2, "CycleConfig"."panelChannelId"),
               "announceChannelId" = COALESCE(?3, "CycleConfig"."announceChannelId"),
               "announceRoleId" = COALESCE(?4, "CycleConfig"."announceRoleId"),
               "updatedAt" = ?5"#,
    )
    .bind(guild)
    .bind(&changes.panel_channel_id)
    .bind(&changes.announce_channel_id)
    .bind(&changes.announce_role_id)
    .bind(now)
    .execute(db)
    .await?;
    get(db, guild).await
}

/// Retient le message du panneau, après l'avoir (re)publié.
pub async fn set_panel_message(db: &SqlitePool, guild: &str, message_id: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "CycleConfig" SET "panelMessageId" = ? WHERE "guildId" = ?"#)
        .bind(message_id)
        .bind(guild)
        .execute(db)
        .await?;
    Ok(())
}

/// Serveurs Discord qui ont un panneau du cycle.
pub async fn guilds_with_panel(db: &SqlitePool) -> Result<Vec<String>> {
    let rows: Vec<(String,)> =
        sqlx::query_as(r#"SELECT "guildId" FROM "CycleConfig" WHERE "panelChannelId" IS NOT NULL"#)
            .fetch_all(db)
            .await?;
    Ok(rows.into_iter().map(|(guild,)| guild).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn settings_are_kept_per_guild() {
        let dir = std::env::temp_dir().join(format!("cycle-config-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        assert_eq!(get(&db, "g1").await.unwrap(), CycleConfig::default());

        let now = DbTime::now();
        let panel = Changes { panel_channel_id: Some("10".into()), ..Default::default() };
        update(&db, "g1", &panel, now).await.unwrap();
        set_panel_message(&db, "g1", "99").await.unwrap();
        let announce = Changes {
            announce_channel_id: Some("20".into()),
            announce_role_id: Some("30".into()),
            ..Default::default()
        };
        let config = update(&db, "g1", &announce, now).await.unwrap();
        // Le reste n'est pas touché.
        assert_eq!(config.panel_channel_id.as_deref(), Some("10"));
        assert_eq!(config.panel_message_id.as_deref(), Some("99"));
        assert_eq!(
            (config.announce_channel_id.as_deref(), config.announce_role_id.as_deref()),
            (Some("20"), Some("30"))
        );
        // Même salon : le message est gardé ; autre salon : il sera republié.
        assert_eq!(update(&db, "g1", &panel, now).await.unwrap().panel_message_id.as_deref(), Some("99"));
        let moved = Changes { panel_channel_id: Some("11".into()), ..Default::default() };
        assert_eq!(update(&db, "g1", &moved, now).await.unwrap().panel_message_id, None);

        assert_eq!(get(&db, "g2").await.unwrap(), CycleConfig::default());
        assert_eq!(guilds_with_panel(&db).await.unwrap(), ["g1"]);

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
