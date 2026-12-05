//! Réglages de la recherche de mates par serveur Discord (`MatesConfig`) :
//! salon du panneau, où chaque recherche est publiée et les abonnés appelés.
//! Les vocaux de groupe s'ouvrent dans la catégorie des vocaux à la demande
//! (`/config vocal categorie:…`) : un seul mécanisme de vocaux temporaires.

use crate::{
    modules::{
        status::{ModuleStatus, module, optional_ref, required_ref},
        status_lot1::Probe,
    },
    util::time::DbTime,
};
use anyhow::Result;
use sqlx::SqlitePool;

#[derive(Clone, Debug, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct MatesConfig {
    #[sqlx(rename = "channelId")]
    pub channel_id: Option<String>,
    #[sqlx(rename = "panelMessageId")]
    pub panel_message_id: Option<String>,
}

pub async fn get(db: &SqlitePool, guild: &str) -> Result<MatesConfig> {
    Ok(sqlx::query_as(r#"SELECT "channelId", "panelMessageId" FROM "MatesConfig" WHERE "guildId" = ?"#)
        .bind(guild)
        .fetch_optional(db)
        .await?
        .unwrap_or_default())
}

/// Règle le salon. Un nouveau salon oublie l'ancien panneau.
pub async fn set_channel(db: &SqlitePool, guild: &str, channel: &str, now: DbTime) -> Result<MatesConfig> {
    sqlx::query(
        r#"INSERT INTO "MatesConfig" ("guildId", "channelId", "updatedAt") VALUES (?1, ?2, ?3)
           ON CONFLICT ("guildId") DO UPDATE SET
               "panelMessageId" = CASE WHEN ?2 IS NOT "MatesConfig"."channelId"
                                       THEN NULL ELSE "MatesConfig"."panelMessageId" END,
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
    sqlx::query(r#"UPDATE "MatesConfig" SET "panelMessageId" = ? WHERE "guildId" = ?"#)
        .bind(message_id)
        .bind(guild)
        .execute(db)
        .await?;
    Ok(())
}

/// État pour `/config etat` et le site. `voice_category` : catégorie des vocaux à la demande.
pub fn status(config: &MatesConfig, voice_category: Option<&str>, channel: Probe) -> ModuleStatus {
    module(
        "mates",
        "Recherche de mates",
        true,
        vec![
            required_ref(
                "Salon des recherches",
                channel(config.channel_id.as_deref()),
                "Sans lui, pas de panneau ni d'appel aux abonnés : les recherches restent sur le site et `/mates`.",
                "/config mates salon:#…",
            ),
            optional_ref(
                "Vocaux de groupe",
                channel(voice_category),
                "Pas de vocal ouvert quand un groupe est complet.",
                "/config vocal categorie:…",
            ),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::status::Status;

    #[tokio::test]
    async fn a_new_channel_forgets_the_old_panel() {
        let dir = std::env::temp_dir().join(format!("mates-config-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        assert_eq!(get(&db, "g1").await.unwrap(), MatesConfig::default());
        set_channel(&db, "g1", "10", DbTime::now()).await.unwrap();
        set_panel_message(&db, "g1", "99").await.unwrap();
        let same = set_channel(&db, "g1", "10", DbTime::now()).await.unwrap();
        assert_eq!(same.panel_message_id.as_deref(), Some("99"));
        let moved = set_channel(&db, "g1", "11", DbTime::now()).await.unwrap();
        assert_eq!((moved.channel_id.as_deref(), moved.panel_message_id), (Some("11"), None));
        assert_eq!(get(&db, "g2").await.unwrap(), MatesConfig::default());
        std::fs::remove_dir_all(dir).ok();
    }

    fn probe(id: Option<&str>) -> Option<Result<(), String>> {
        id.map(|id| if id == "9" { Err(format!("{id} introuvable")) } else { Ok(()) })
    }

    #[test]
    fn the_search_needs_its_channel_and_may_open_voice_channels() {
        let fresh = status(&MatesConfig::default(), None, &probe);
        assert_eq!(fresh.status, Status::Incomplete);
        assert_eq!(fresh.checks[0].fix.as_deref(), Some("/config mates salon:#…"));
        let ready = MatesConfig { channel_id: Some("1".into()), ..MatesConfig::default() };
        assert_eq!(status(&ready, None, &probe).status, Status::Ok, "les vocaux sont facultatifs");
        assert_eq!(status(&ready, Some("9"), &probe).status, Status::Incomplete, "catégorie supprimée");
    }
}
