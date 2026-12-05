//! Réglages de la page publique par serveur Discord (`PublicPage`).

use super::Settings;
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

/// Réglages enregistrés, avec l'auteur et la date de la dernière modification.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Stored {
    pub enabled: bool,
    pub name: Option<String>,
    #[sqlx(rename = "logoUrl")]
    pub logo_url: Option<String>,
    pub text: Option<String>,
    #[sqlx(rename = "showHeadcount")]
    pub show_headcount: bool,
    #[sqlx(rename = "applyUrl")]
    pub apply_url: Option<String>,
    #[sqlx(rename = "updatedBy")]
    pub updated_by: String,
    #[sqlx(rename = "updatedAt")]
    pub updated_at: DbTime,
}

impl Stored {
    pub fn settings(&self) -> Settings {
        Settings {
            enabled: self.enabled,
            name: self.name.clone(),
            logo_url: self.logo_url.clone(),
            text: self.text.clone(),
            show_headcount: self.show_headcount,
            apply_url: self.apply_url.clone(),
        }
    }
}

/// Réglages du serveur ; `None` : jamais enregistrés (page désactivée).
pub async fn get(db: &SqlitePool, guild: &str) -> Result<Option<Stored>> {
    Ok(sqlx::query_as(
        r#"SELECT "enabled", "name", "logoUrl", "text", "showHeadcount", "applyUrl", "updatedBy", "updatedAt"
           FROM "PublicPage" WHERE "guildId" = ?"#,
    )
    .bind(guild)
    .fetch_optional(db)
    .await?)
}

/// Remplace les réglages (déjà vérifiés) du serveur.
pub async fn save(db: &SqlitePool, guild: &str, settings: &Settings, by: &str, now: DbTime) -> Result<Stored> {
    sqlx::query(
        r#"INSERT INTO "PublicPage" ("guildId", "enabled", "name", "logoUrl", "text", "showHeadcount", "applyUrl",
                                     "updatedBy", "updatedAt")
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
           ON CONFLICT ("guildId") DO UPDATE SET
               "enabled" = ?2, "name" = ?3, "logoUrl" = ?4, "text" = ?5, "showHeadcount" = ?6, "applyUrl" = ?7,
               "updatedBy" = ?8, "updatedAt" = ?9"#,
    )
    .bind(guild)
    .bind(settings.enabled)
    .bind(&settings.name)
    .bind(&settings.logo_url)
    .bind(&settings.text)
    .bind(settings.show_headcount)
    .bind(&settings.apply_url)
    .bind(by)
    .bind(now)
    .execute(db)
    .await?;
    get(db, guild).await?.ok_or_else(|| anyhow::anyhow!("page publique introuvable après enregistrement"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn settings_are_saved_per_guild() {
        let dir = std::env::temp_dir().join(format!("page-publique-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        assert_eq!(get(&db, "g1").await.unwrap(), None);

        let first = Settings {
            enabled: true,
            name: Some("Les Robots".into()),
            text: Some("Bonjour".into()),
            show_headcount: true,
            apply_url: Some("https://discord.gg/abc".into()),
            ..Settings::default()
        };
        let saved = save(&db, "g1", &first, "46", DbTime::now()).await.unwrap();
        assert_eq!((saved.settings(), saved.updated_by.as_str()), (first, "46"));

        // Un nouvel enregistrement remplace tout, champs vidés compris.
        let off = Settings::default();
        let saved = save(&db, "g1", &off, "47", DbTime::now()).await.unwrap();
        assert_eq!((saved.settings(), saved.updated_by.as_str()), (off, "47"));
        assert_eq!(get(&db, "g2").await.unwrap(), None);
        std::fs::remove_dir_all(dir).ok();
    }
}
