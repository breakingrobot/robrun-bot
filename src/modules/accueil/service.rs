//! Réglages de l'accueil par serveur Discord (`AccueilConfig`).

use super::Settings;
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

#[derive(sqlx::FromRow)]
struct Row {
    #[sqlx(rename = "channelId")]
    channel_id: Option<String>,
    text: Option<String>,
    #[sqlx(rename = "imageUrl")]
    image_url: Option<String>,
    #[sqlx(rename = "rulesChannelId")]
    rules_channel_id: Option<String>,
    #[sqlx(rename = "applyChannelId")]
    apply_channel_id: Option<String>,
    #[sqlx(rename = "generalChannelId")]
    general_channel_id: Option<String>,
    #[sqlx(rename = "leaveChannelId")]
    leave_channel_id: Option<String>,
    #[sqlx(rename = "leaveEnabled")]
    leave_enabled: bool,
}

impl From<Row> for Settings {
    fn from(row: Row) -> Self {
        Self {
            channel_id: row.channel_id,
            text: row.text,
            image_url: row.image_url,
            rules_channel_id: row.rules_channel_id,
            apply_channel_id: row.apply_channel_id,
            general_channel_id: row.general_channel_id,
            leave_channel_id: row.leave_channel_id,
            leave_enabled: row.leave_enabled,
        }
    }
}

/// Réglages du serveur ; jamais enregistrés : réglages par défaut (rien d'envoyé).
pub async fn get(db: &SqlitePool, guild: &str) -> Result<Settings> {
    let row: Option<Row> = sqlx::query_as(
        r#"SELECT "channelId", "text", "imageUrl", "rulesChannelId", "applyChannelId", "generalChannelId",
                  "leaveChannelId", "leaveEnabled"
           FROM "AccueilConfig" WHERE "guildId" = ?"#,
    )
    .bind(guild)
    .fetch_optional(db)
    .await?;
    Ok(row.map(Settings::from).unwrap_or_default())
}

/// Date de la dernière modification des réglages ; `None` : jamais réglés.
pub async fn updated_at(db: &SqlitePool, guild: &str) -> Result<Option<DbTime>> {
    let row: Option<(DbTime,)> = sqlx::query_as(r#"SELECT "updatedAt" FROM "AccueilConfig" WHERE "guildId" = ?"#)
        .bind(guild)
        .fetch_optional(db)
        .await?;
    Ok(row.map(|(at,)| at))
}

/// Remplace les réglages (déjà vérifiés) du serveur.
pub async fn save(db: &SqlitePool, guild: &str, settings: &Settings, now: DbTime) -> Result<Settings> {
    sqlx::query(
        r#"INSERT INTO "AccueilConfig" ("guildId", "channelId", "text", "imageUrl", "rulesChannelId",
                                        "applyChannelId", "generalChannelId", "leaveChannelId", "leaveEnabled",
                                        "updatedAt")
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
           ON CONFLICT ("guildId") DO UPDATE SET
               "channelId" = ?2, "text" = ?3, "imageUrl" = ?4, "rulesChannelId" = ?5, "applyChannelId" = ?6,
               "generalChannelId" = ?7, "leaveChannelId" = ?8, "leaveEnabled" = ?9, "updatedAt" = ?10"#,
    )
    .bind(guild)
    .bind(&settings.channel_id)
    .bind(&settings.text)
    .bind(&settings.image_url)
    .bind(&settings.rules_channel_id)
    .bind(&settings.apply_channel_id)
    .bind(&settings.general_channel_id)
    .bind(&settings.leave_channel_id)
    .bind(settings.leave_enabled)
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
    async fn settings_are_saved_per_guild_and_fully_replaced() {
        let dir = std::env::temp_dir().join(format!("accueil-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        assert_eq!(get(&db, "g1").await.unwrap(), Settings::default());
        assert!(get(&db, "g1").await.unwrap().leave_enabled, "départs actifs par défaut");
        assert_eq!(updated_at(&db, "g1").await.unwrap(), None);

        let full = Settings {
            channel_id: Some("1".into()),
            text: Some("Salut !".into()),
            image_url: Some("https://exemple.fr/a.png".into()),
            rules_channel_id: Some("2".into()),
            apply_channel_id: Some("3".into()),
            general_channel_id: Some("4".into()),
            leave_channel_id: Some("5".into()),
            leave_enabled: false,
        };
        let at = utc(2026, 12, 5, 20, 0, 0);
        assert_eq!(save(&db, "g1", &full, at).await.unwrap(), full);
        assert_eq!(get(&db, "g1").await.unwrap(), full);
        assert_eq!(updated_at(&db, "g1").await.unwrap(), Some(at));
        assert_eq!(get(&db, "g2").await.unwrap(), Settings::default(), "borné au serveur");

        // Un nouvel enregistrement remplace tout, champs vidés compris.
        let only_channel = Settings { channel_id: Some("9".into()), ..Settings::default() };
        assert_eq!(save(&db, "g1", &only_channel, utc(2026, 12, 6, 8, 0, 0)).await.unwrap(), only_channel);
        std::fs::remove_dir_all(dir).ok();
    }
}
