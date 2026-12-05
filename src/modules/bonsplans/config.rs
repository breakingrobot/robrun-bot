//! Réglages des bons plans par serveur Discord (`BonPlanConfig`) : salon du
//! panneau.

use crate::modules::{
    status::{ModuleStatus, module, required_ref},
    status_lot1::Probe,
};
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

#[derive(Clone, Debug, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct BonPlanConfig {
    #[sqlx(rename = "channelId")]
    pub channel_id: Option<String>,
    #[sqlx(rename = "panelMessageId")]
    pub panel_message_id: Option<String>,
}

pub async fn get(db: &SqlitePool, guild: &str) -> Result<BonPlanConfig> {
    Ok(sqlx::query_as(r#"SELECT "channelId", "panelMessageId" FROM "BonPlanConfig" WHERE "guildId" = ?"#)
        .bind(guild)
        .fetch_optional(db)
        .await?
        .unwrap_or_default())
}

/// Règle le salon du panneau. Un nouveau salon oublie l'ancien panneau.
pub async fn set_channel(db: &SqlitePool, guild: &str, channel: &str, now: DbTime) -> Result<BonPlanConfig> {
    sqlx::query(
        r#"INSERT INTO "BonPlanConfig" ("guildId", "channelId", "updatedAt") VALUES (?1, ?2, ?3)
           ON CONFLICT ("guildId") DO UPDATE SET
               "panelMessageId" = CASE WHEN ?2 IS NOT "BonPlanConfig"."channelId"
                                       THEN NULL ELSE "BonPlanConfig"."panelMessageId" END,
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

pub async fn set_panel_message(db: &SqlitePool, guild: &str, message_id: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "BonPlanConfig" SET "panelMessageId" = ? WHERE "guildId" = ?"#)
        .bind(message_id)
        .bind(guild)
        .execute(db)
        .await?;
    Ok(())
}

/// État pour `/config etat` et le site.
pub fn status(config: &BonPlanConfig, channel: Probe) -> ModuleStatus {
    module(
        "bonsplans",
        "Bons plans",
        true,
        vec![required_ref(
            "Salon des bons plans",
            channel(config.channel_id.as_deref()),
            "Sans lui, pas de panneau : les bons plans restent sur le site et dans `/bonplan`.",
            "/config bonsplans salon:#…",
        )],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tips_need_their_channel() {
        let probe = |id: Option<&str>| id.map(|_| Ok(()));
        let fresh = status(&BonPlanConfig::default(), &probe);
        assert_eq!(fresh.status, crate::modules::status::Status::Incomplete);
        assert_eq!(fresh.checks[0].fix.as_deref(), Some("/config bonsplans salon:#…"));
        let ready = BonPlanConfig { channel_id: Some("1".into()), ..BonPlanConfig::default() };
        assert_eq!(status(&ready, &probe).status, crate::modules::status::Status::Ok);
    }

    #[tokio::test]
    async fn a_new_channel_forgets_the_old_panel() {
        let dir = std::env::temp_dir().join(format!("bonsplans-config-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        assert_eq!(get(&db, "g1").await.unwrap(), BonPlanConfig::default());
        set_channel(&db, "g1", "10", DbTime::now()).await.unwrap();
        set_panel_message(&db, "g1", "99").await.unwrap();
        let same = set_channel(&db, "g1", "10", DbTime::now()).await.unwrap();
        assert_eq!(same.panel_message_id.as_deref(), Some("99"));
        let moved = set_channel(&db, "g1", "11", DbTime::now()).await.unwrap();
        assert_eq!((moved.channel_id.as_deref(), moved.panel_message_id), (Some("11"), None));
        assert_eq!(get(&db, "g2").await.unwrap(), BonPlanConfig::default());
        std::fs::remove_dir_all(dir).ok();
    }
}
