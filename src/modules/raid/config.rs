//! Réglages de l'alerte raid par serveur Discord (`RaidConfig`) : salon du
//! panneau (où chaque alerte est publiée), rôle Défense, catégorie des vocaux
//! de défense et délais anti-abus.

use super::{COOLDOWN_MAX_MINUTES, HOURLY_LIMIT_MAX, Limits};
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct RaidConfig {
    #[sqlx(rename = "channelId")]
    pub channel_id: Option<String>,
    #[sqlx(rename = "panelMessageId")]
    pub panel_message_id: Option<String>,
    #[sqlx(rename = "defenseRoleId")]
    pub defense_role_id: Option<String>,
    #[sqlx(rename = "voiceCategoryId")]
    pub voice_category_id: Option<String>,
    #[sqlx(rename = "baseCooldownMinutes")]
    pub base_cooldown_minutes: i64,
    #[sqlx(rename = "hourlyLimit")]
    pub hourly_limit: i64,
}

impl Default for RaidConfig {
    fn default() -> Self {
        let limits = Limits::default();
        Self {
            channel_id: None,
            panel_message_id: None,
            defense_role_id: None,
            voice_category_id: None,
            base_cooldown_minutes: limits.base_cooldown_minutes,
            hourly_limit: limits.hourly_limit,
        }
    }
}

impl RaidConfig {
    pub fn limits(&self) -> Limits {
        Limits { base_cooldown_minutes: self.base_cooldown_minutes, hourly_limit: self.hourly_limit }
    }
}

pub async fn get(db: &SqlitePool, guild: &str) -> Result<RaidConfig> {
    Ok(sqlx::query_as(
        r#"SELECT "channelId", "panelMessageId", "defenseRoleId", "voiceCategoryId", "baseCooldownMinutes",
                  "hourlyLimit"
           FROM "RaidConfig" WHERE "guildId" = ?"#,
    )
    .bind(guild)
    .fetch_optional(db)
    .await?
    .unwrap_or_default())
}

/// Changements demandés : `None` laisse le réglage tel quel.
#[derive(Clone, Debug, Default)]
pub struct Changes {
    pub channel_id: Option<String>,
    pub defense_role_id: Option<String>,
    pub voice_category_id: Option<String>,
    /// Retire la catégorie des vocaux : plus de vocal de défense.
    pub clear_voice: bool,
    pub base_cooldown_minutes: Option<i64>,
    pub hourly_limit: Option<i64>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.channel_id.is_none()
            && self.defense_role_id.is_none()
            && self.voice_category_id.is_none()
            && !self.clear_voice
            && self.base_cooldown_minutes.is_none()
            && self.hourly_limit.is_none()
    }

    /// Bornes des délais, et pas à la fois une catégorie et son retrait.
    /// Bornes des réglages ; `guild` : le rôle @everyone (même identifiant) n'est pas un rôle Défense.
    pub fn check(&self, guild: &str) -> Result<(), String> {
        if self.defense_role_id.as_deref() == Some(guild) {
            return Err(
                "@everyone n'est pas un rôle Défense : choisis le rôle de ceux qui veulent être appelés.".to_owned()
            );
        }
        if self.clear_voice && self.voice_category_id.is_some() {
            return Err("Choisis : `categorie_vocaux:` pour régler la catégorie, ou `sans_vocaux:true` pour la \
                        retirer, pas les deux."
                .to_owned());
        }
        if self.base_cooldown_minutes.is_some_and(|m| !(0..=COOLDOWN_MAX_MINUTES).contains(&m)) {
            return Err(format!("Le délai par base va de 0 à {COOLDOWN_MAX_MINUTES} minutes."));
        }
        if self.hourly_limit.is_some_and(|n| !(1..=HOURLY_LIMIT_MAX).contains(&n)) {
            return Err(format!("Le nombre d'alertes par heure va de 1 à {HOURLY_LIMIT_MAX}."));
        }
        Ok(())
    }
}

/// Applique les changements (déjà vérifiés). Un nouveau salon oublie l'ancien panneau.
pub async fn update(db: &SqlitePool, guild: &str, changes: &Changes, now: DbTime) -> Result<RaidConfig> {
    let defaults = Limits::default();
    sqlx::query(
        r#"INSERT INTO "RaidConfig" ("guildId", "channelId", "defenseRoleId", "voiceCategoryId",
                                     "baseCooldownMinutes", "hourlyLimit", "updatedAt")
           VALUES (?1, ?2, ?3, ?4, COALESCE(?5, ?8), COALESCE(?6, ?9), ?7)
           ON CONFLICT ("guildId") DO UPDATE SET
               "panelMessageId" = CASE WHEN ?2 IS NOT NULL AND ?2 IS NOT "RaidConfig"."channelId"
                                       THEN NULL ELSE "RaidConfig"."panelMessageId" END,
               "channelId" = COALESCE(?2, "RaidConfig"."channelId"),
               "defenseRoleId" = COALESCE(?3, "RaidConfig"."defenseRoleId"),
               "voiceCategoryId" = CASE WHEN ?10 THEN NULL ELSE COALESCE(?4, "RaidConfig"."voiceCategoryId") END,
               "baseCooldownMinutes" = COALESCE(?5, "RaidConfig"."baseCooldownMinutes"),
               "hourlyLimit" = COALESCE(?6, "RaidConfig"."hourlyLimit"),
               "updatedAt" = ?7"#,
    )
    .bind(guild)
    .bind(&changes.channel_id)
    .bind(&changes.defense_role_id)
    .bind(&changes.voice_category_id)
    .bind(changes.base_cooldown_minutes)
    .bind(changes.hourly_limit)
    .bind(now)
    .bind(defaults.base_cooldown_minutes)
    .bind(defaults.hourly_limit)
    .bind(changes.clear_voice)
    .execute(db)
    .await?;
    get(db, guild).await
}

pub async fn set_panel_message(db: &SqlitePool, guild: &str, message_id: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "RaidConfig" SET "panelMessageId" = ? WHERE "guildId" = ?"#)
        .bind(message_id)
        .bind(guild)
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_is_not_a_defense_role() {
        let everyone = Changes { defense_role_id: Some("g1".to_owned()), ..Changes::default() };
        assert!(everyone.check("g1").is_err());
        assert_eq!(Changes { defense_role_id: Some("r1".to_owned()), ..Changes::default() }.check("g1"), Ok(()));
    }

    #[test]
    fn delays_stay_within_bounds() {
        assert_eq!(Changes { base_cooldown_minutes: Some(0), ..Changes::default() }.check("g1"), Ok(()));
        assert!(Changes { base_cooldown_minutes: Some(61), ..Changes::default() }.check("g1").is_err());
        assert!(Changes { hourly_limit: Some(0), ..Changes::default() }.check("g1").is_err());
        let both = Changes { voice_category_id: Some("1".into()), clear_voice: true, ..Changes::default() };
        assert!(both.check("g1").is_err());
        assert!(Changes::default().is_empty());
    }

    #[tokio::test]
    async fn settings_keep_what_is_not_changed() {
        let dir = std::env::temp_dir().join(format!("raid-config-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        assert_eq!(get(&db, "g1").await.unwrap(), RaidConfig::default());
        let first = Changes {
            channel_id: Some("10".into()),
            defense_role_id: Some("30".into()),
            voice_category_id: Some("20".into()),
            ..Changes::default()
        };
        let set = update(&db, "g1", &first, DbTime::now()).await.unwrap();
        assert_eq!(set.limits(), Limits::default());
        set_panel_message(&db, "g1", "99").await.unwrap();
        let limits = Changes { hourly_limit: Some(5), clear_voice: true, ..Changes::default() };
        let kept = update(&db, "g1", &limits, DbTime::now()).await.unwrap();
        assert_eq!((kept.channel_id.as_deref(), kept.panel_message_id.as_deref()), (Some("10"), Some("99")));
        assert_eq!((kept.defense_role_id.as_deref(), kept.voice_category_id.as_deref()), (Some("30"), None));
        assert_eq!(kept.limits(), Limits { base_cooldown_minutes: 5, hourly_limit: 5 });
        let channel = Changes { channel_id: Some("11".into()), ..Changes::default() };
        let moved = update(&db, "g1", &channel, DbTime::now()).await.unwrap();
        assert_eq!(moved.panel_message_id, None);
        assert_eq!(get(&db, "g2").await.unwrap(), RaidConfig::default());
        std::fs::remove_dir_all(dir).ok();
    }
}
