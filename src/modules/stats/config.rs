//! Réglages des stats par serveur Discord (`StatsConfig`) : salon du panneau
//! permanent des classements et message publié.

use crate::modules::{
    status::{ModuleStatus, module, optional_ref, required},
    status_lot1::Probe,
};
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

#[derive(Clone, Debug, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct StatsConfig {
    #[sqlx(rename = "channelId")]
    pub channel_id: Option<String>,
    #[sqlx(rename = "panelMessageId")]
    pub panel_message_id: Option<String>,
}

pub async fn get(db: &SqlitePool, guild: &str) -> Result<StatsConfig> {
    Ok(sqlx::query_as(r#"SELECT "channelId", "panelMessageId" FROM "StatsConfig" WHERE "guildId" = ?"#)
        .bind(guild)
        .fetch_optional(db)
        .await?
        .unwrap_or_default())
}

/// Changement demandé par `/config stats`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// Salon du panneau. Un nouveau salon oublie l'ancien panneau.
    Channel(String),
    /// Plus de panneau : salon et message oubliés.
    Stop,
}

pub async fn update(db: &SqlitePool, guild: &str, change: &Change, now: DbTime) -> Result<StatsConfig> {
    let channel = match change {
        Change::Channel(id) => Some(id.as_str()),
        Change::Stop => None,
    };
    sqlx::query(
        r#"INSERT INTO "StatsConfig" ("guildId", "channelId", "updatedAt") VALUES (?1, ?2, ?3)
           ON CONFLICT ("guildId") DO UPDATE SET
               "panelMessageId" = CASE WHEN ?2 IS NOT "StatsConfig"."channelId"
                                       THEN NULL ELSE "StatsConfig"."panelMessageId" END,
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

/// Retient le message du panneau, après l'avoir (re)publié.
pub async fn set_panel_message(db: &SqlitePool, guild: &str, message_id: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "StatsConfig" SET "panelMessageId" = ? WHERE "guildId" = ?"#)
        .bind(message_id)
        .bind(guild)
        .execute(db)
        .await?;
    Ok(())
}

/// Serveurs Discord qui ont un panneau des classements.
pub async fn guilds_with_panel(db: &SqlitePool) -> Result<Vec<String>> {
    let rows: Vec<(String,)> =
        sqlx::query_as(r#"SELECT "guildId" FROM "StatsConfig" WHERE "channelId" IS NOT NULL"#).fetch_all(db).await?;
    Ok(rows.into_iter().map(|(guild,)| guild).collect())
}

/// État pour `/config etat` et le site. Le panneau est facultatif (`/stats`
/// et le site suffisent) ; réglé, il doit pouvoir être publié : `blocked` dit
/// ce qui en empêche le bot (droit manquant dans le salon).
pub fn status(config: &StatsConfig, channel: Probe, blocked: Option<String>) -> ModuleStatus {
    const LABEL: &str = "Salon du panneau des classements";
    const FIX: &str = "/config stats salon:#…";
    let state = channel(config.channel_id.as_deref());
    let check = match (state, blocked) {
        (Some(Ok(())), Some(problem)) => required(LABEL, false, Some(problem), FIX),
        (state, _) => optional_ref(LABEL, state, "Pas de panneau permanent : `/stats` et le site suffisent.", FIX),
    };
    module("stats", "Stats et classements", true, vec![check])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::status::Status;

    #[tokio::test]
    async fn the_panel_channel_is_kept_per_guild_and_stopping_forgets_it() {
        let dir = std::env::temp_dir().join(format!("stats-config-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        assert_eq!(get(&db, "g1").await.unwrap(), StatsConfig::default());
        update(&db, "g1", &Change::Channel("10".into()), DbTime::now()).await.unwrap();
        set_panel_message(&db, "g1", "99").await.unwrap();
        let same = update(&db, "g1", &Change::Channel("10".into()), DbTime::now()).await.unwrap();
        assert_eq!(same.panel_message_id.as_deref(), Some("99"), "même salon : le panneau reste");
        let moved = update(&db, "g1", &Change::Channel("11".into()), DbTime::now()).await.unwrap();
        assert_eq!((moved.channel_id.as_deref(), moved.panel_message_id), (Some("11"), None));
        update(&db, "g2", &Change::Channel("20".into()), DbTime::now()).await.unwrap();
        assert_eq!(guilds_with_panel(&db).await.unwrap().len(), 2);

        set_panel_message(&db, "g1", "98").await.unwrap();
        let stopped = update(&db, "g1", &Change::Stop, DbTime::now()).await.unwrap();
        assert_eq!(stopped, StatsConfig::default(), "arrêter oublie salon et message");
        assert_eq!(guilds_with_panel(&db).await.unwrap(), ["g2"]);
        assert_eq!(get(&db, "g2").await.unwrap().channel_id.as_deref(), Some("20"), "borné au serveur");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_panel_the_bot_cannot_post_is_a_blocking_problem() {
        let probe = |id: Option<&str>| id.map(|id| if id == "9" { Err("introuvable".to_owned()) } else { Ok(()) });
        let fresh = status(&StatsConfig::default(), &probe, None);
        assert_eq!(fresh.status, Status::Ok, "le panneau est facultatif");
        assert_eq!(fresh.checks[0].fix.as_deref(), Some("/config stats salon:#…"));
        let set = StatsConfig { channel_id: Some("1".into()), ..StatsConfig::default() };
        assert_eq!(status(&set, &probe, None).status, Status::Ok);
        let blocked = status(&set, &probe, Some("Il manque « Intégrer des liens ».".into()));
        assert_eq!(blocked.status, Status::Incomplete, "droit manquant : bloquant");
        assert!(!blocked.checks[0].ok);
        assert!(blocked.checks[0].detail.as_deref().unwrap().contains("Intégrer des liens"));
        let deleted = StatsConfig { channel_id: Some("9".into()), ..StatsConfig::default() };
        assert_eq!(status(&deleted, &probe, None).status, Status::Incomplete, "salon réglé puis supprimé");
    }
}
