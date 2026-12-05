//! Réglages et mémoire de la relève Steam en base : salons des panneaux, avis
//! déjà envoyés, abonnements, accueil.

use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;
use std::collections::{HashMap, HashSet};

/// Réglages Steam d'un serveur (`/config steam`).
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Config {
    /// Panneau « Qui est en jeu ».
    #[sqlx(rename = "presenceChannelId")]
    pub presence_channel_id: Option<String>,
    #[sqlx(rename = "presenceMessageId")]
    pub presence_message_id: Option<String>,
    /// Panneau « Lier ton compte Steam ».
    #[sqlx(rename = "linkChannelId")]
    pub link_channel_id: Option<String>,
    #[sqlx(rename = "linkMessageId")]
    pub link_message_id: Option<String>,
    /// Accueil et relances en message privé.
    pub welcome: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            presence_channel_id: None,
            presence_message_id: None,
            link_channel_id: None,
            link_message_id: None,
            welcome: true,
        }
    }
}

pub async fn config(db: &SqlitePool, guild: &str) -> Result<Config> {
    let found: Option<Config> = sqlx::query_as(
        r#"SELECT "presenceChannelId", "presenceMessageId", "linkChannelId", "linkMessageId", "welcome"
           FROM "SteamConfig" WHERE "guildId" = ?"#,
    )
    .bind(guild)
    .fetch_optional(db)
    .await?;
    Ok(found.unwrap_or_default())
}

pub async fn save_config(db: &SqlitePool, guild: &str, config: &Config) -> Result<()> {
    sqlx::query(
        r#"INSERT INTO "SteamConfig" ("guildId", "presenceChannelId", "presenceMessageId", "linkChannelId",
                                      "linkMessageId", "welcome", "updatedAt")
           VALUES (?, ?, ?, ?, ?, ?, ?)
           ON CONFLICT ("guildId") DO UPDATE SET
               "presenceChannelId" = excluded."presenceChannelId", "presenceMessageId" = excluded."presenceMessageId",
               "linkChannelId" = excluded."linkChannelId", "linkMessageId" = excluded."linkMessageId",
               "welcome" = excluded."welcome", "updatedAt" = excluded."updatedAt""#,
    )
    .bind(guild)
    .bind(&config.presence_channel_id)
    .bind(&config.presence_message_id)
    .bind(&config.link_channel_id)
    .bind(&config.link_message_id)
    .bind(config.welcome)
    .bind(DbTime::now())
    .execute(db)
    .await?;
    Ok(())
}

/// Serveurs à relever : ceux qui ont des comptes liés ou un panneau « Qui est en jeu ».
pub async fn poll_guilds(db: &SqlitePool) -> Result<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"SELECT "guildId" FROM "SteamLink"
           UNION SELECT "guildId" FROM "SteamConfig" WHERE "presenceChannelId" IS NOT NULL"#,
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(guild,)| guild).collect())
}

/// Membres à qui la marche à suivre « profil privé » a déjà été envoyée.
pub async fn private_notified(db: &SqlitePool, guild: &str) -> Result<HashSet<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"SELECT "userId" FROM "SteamPresence" WHERE "guildId" = ? AND "privateNotifiedAt" IS NOT NULL"#,
    )
    .bind(guild)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(user,)| user).collect())
}

/// Note (ou efface, `None`) l'envoi de la marche à suivre « profil privé ».
pub async fn set_private_notified(db: &SqlitePool, guild: &str, user: &str, at: Option<DbTime>) -> Result<()> {
    sqlx::query(r#"UPDATE "SteamPresence" SET "privateNotifiedAt" = ? WHERE "guildId" = ? AND "userId" = ?"#)
        .bind(at)
        .bind(guild)
        .bind(user)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn watching(db: &SqlitePool, guild: &str, user: &str) -> Result<bool> {
    let found: Option<(String,)> =
        sqlx::query_as(r#"SELECT "userId" FROM "SteamWatch" WHERE "guildId" = ? AND "userId" = ?"#)
            .bind(guild)
            .bind(user)
            .fetch_optional(db)
            .await?;
    Ok(found.is_some())
}

/// Abonne ou désabonne un membre à « préviens-moi quand mon équipe se connecte ».
pub async fn set_watch(db: &SqlitePool, guild: &str, user: &str, on: bool) -> Result<()> {
    let sql = if on {
        r#"INSERT INTO "SteamWatch" ("guildId", "userId") VALUES (?, ?) ON CONFLICT DO NOTHING"#
    } else {
        r#"DELETE FROM "SteamWatch" WHERE "guildId" = ? AND "userId" = ?"#
    };
    sqlx::query(sql).bind(guild).bind(user).execute(db).await?;
    Ok(())
}

pub async fn watchers(db: &SqlitePool, guild: &str) -> Result<HashSet<String>> {
    let rows: Vec<(String,)> =
        sqlx::query_as(r#"SELECT "userId" FROM "SteamWatch" WHERE "guildId" = ?"#).bind(guild).fetch_all(db).await?;
    Ok(rows.into_iter().map(|(user,)| user).collect())
}

/// Derniers messages « ton coéquipier est en jeu » : (abonné, coéquipier) → date.
pub async fn watch_notices(db: &SqlitePool, guild: &str) -> Result<HashMap<(String, String), DbTime>> {
    let rows: Vec<(String, String, DbTime)> =
        sqlx::query_as(r#"SELECT "watcherId", "userId", "notifiedAt" FROM "SteamWatchNotice" WHERE "guildId" = ?"#)
            .bind(guild)
            .fetch_all(db)
            .await?;
    Ok(rows.into_iter().map(|(watcher, user, at)| ((watcher, user), at)).collect())
}

pub async fn record_watch_notice(db: &SqlitePool, guild: &str, watcher: &str, user: &str, at: DbTime) -> Result<()> {
    sqlx::query(
        r#"INSERT INTO "SteamWatchNotice" ("guildId", "watcherId", "userId", "notifiedAt") VALUES (?, ?, ?, ?)
           ON CONFLICT ("guildId", "watcherId", "userId") DO UPDATE SET "notifiedAt" = excluded."notifiedAt""#,
    )
    .bind(guild)
    .bind(watcher)
    .bind(user)
    .bind(at)
    .execute(db)
    .await?;
    Ok(())
}

/// Efface ce que la relève retient d'un membre délié, en plus de `service::unlink`.
pub async fn forget(db: &SqlitePool, guild: &str, user: &str) -> Result<()> {
    sqlx::query(r#"DELETE FROM "SteamWatchNotice" WHERE "guildId" = ? AND ("watcherId" = ? OR "userId" = ?)"#)
        .bind(guild)
        .bind(user)
        .bind(user)
        .execute(db)
        .await?;
    Ok(())
}

/// Accueil déjà commencé : (premier envoi, nombre de messages partis).
pub async fn welcome_of(db: &SqlitePool, guild: &str, user: &str) -> Result<Option<(DbTime, i64)>> {
    Ok(sqlx::query_as(r#"SELECT "firstSentAt", "sentCount" FROM "SteamWelcome" WHERE "guildId" = ? AND "userId" = ?"#)
        .bind(guild)
        .bind(user)
        .fetch_optional(db)
        .await?)
}

/// Note un message d'accueil parti (le premier ou une relance).
pub async fn record_welcome(db: &SqlitePool, guild: &str, user: &str, at: DbTime) -> Result<()> {
    sqlx::query(
        r#"INSERT INTO "SteamWelcome" ("guildId", "userId", "firstSentAt", "lastSentAt", "sentCount")
           VALUES (?, ?, ?, ?, 1)
           ON CONFLICT ("guildId", "userId") DO UPDATE SET
               "lastSentAt" = excluded."lastSentAt", "sentCount" = "sentCount" + 1"#,
    )
    .bind(guild)
    .bind(user)
    .bind(at)
    .bind(at)
    .execute(db)
    .await?;
    Ok(())
}

/// Accueil en attente de relance, tous serveurs : membre toujours sans compte
/// lié, accueil actif sur son serveur, moins de `max` messages partis.
pub async fn pending_welcomes(db: &SqlitePool, max: i64) -> Result<Vec<(String, String, DbTime, i64)>> {
    Ok(sqlx::query_as(
        r#"SELECT w."guildId", w."userId", w."firstSentAt", w."sentCount" FROM "SteamWelcome" w
           LEFT JOIN "SteamConfig" c ON c."guildId" = w."guildId"
           WHERE w."sentCount" < ? AND COALESCE(c."welcome", 1) = 1
             AND NOT EXISTS (SELECT 1 FROM "SteamLink" l WHERE l."guildId" = w."guildId" AND l."userId" = w."userId")"#,
    )
    .bind(max)
    .fetch_all(db)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::steam::{
        State,
        service::{NewLink, link, unlink},
    };

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("steam-store-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    #[tokio::test]
    async fn the_config_defaults_and_round_trips() {
        let (db, dir) = temp_db().await;
        assert_eq!(config(&db, "g1").await.unwrap(), Config::default());
        assert!(poll_guilds(&db).await.unwrap().is_empty());

        let saved = Config { presence_channel_id: Some("5".into()), welcome: false, ..Config::default() };
        save_config(&db, "g1", &saved).await.unwrap();
        assert_eq!(config(&db, "g1").await.unwrap(), saved);
        assert_eq!(config(&db, "g2").await.unwrap(), Config::default(), "borné au serveur");
        assert_eq!(poll_guilds(&db).await.unwrap(), ["g1"]);

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn notices_and_subscriptions_are_remembered() {
        let (db, dir) = temp_db().await;
        super::super::service::observe_linked(&db, "g1", "u1", &State::Private, DbTime::now()).await.unwrap();
        set_private_notified(&db, "g1", "u1", Some(DbTime::now())).await.unwrap();
        assert_eq!(private_notified(&db, "g1").await.unwrap(), HashSet::from(["u1".to_owned()]));
        assert!(private_notified(&db, "g2").await.unwrap().is_empty());
        // La relève suivante ne remet pas la marque à zéro.
        super::super::service::observe_linked(&db, "g1", "u1", &State::Private, DbTime::now()).await.unwrap();
        assert_eq!(private_notified(&db, "g1").await.unwrap().len(), 1);
        set_private_notified(&db, "g1", "u1", None).await.unwrap();
        assert!(private_notified(&db, "g1").await.unwrap().is_empty());

        set_watch(&db, "g1", "u1", true).await.unwrap();
        set_watch(&db, "g1", "u1", true).await.unwrap();
        assert!(watching(&db, "g1", "u1").await.unwrap());
        assert!(!watching(&db, "g2", "u1").await.unwrap());
        assert_eq!(watchers(&db, "g1").await.unwrap().len(), 1);
        set_watch(&db, "g1", "u1", false).await.unwrap();
        assert!(watchers(&db, "g1").await.unwrap().is_empty());

        let at = DbTime(chrono::DateTime::from_timestamp(1_796_000_000, 0).unwrap());
        record_watch_notice(&db, "g1", "u1", "u2", at).await.unwrap();
        record_watch_notice(&db, "g1", "u1", "u2", at).await.unwrap();
        let notices = watch_notices(&db, "g1").await.unwrap();
        assert_eq!(notices.get(&("u1".to_owned(), "u2".to_owned())), Some(&at));
        forget(&db, "g1", "u2").await.unwrap();
        assert!(watch_notices(&db, "g1").await.unwrap().is_empty());

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn welcomes_wait_until_the_member_links() {
        let (db, dir) = temp_db().await;
        let at = DbTime(chrono::DateTime::from_timestamp(1_796_000_000, 0).unwrap());
        record_welcome(&db, "g1", "u1", at).await.unwrap();
        record_welcome(&db, "g1", "u2", at).await.unwrap();
        record_welcome(&db, "g1", "u2", at).await.unwrap();
        assert_eq!(welcome_of(&db, "g1", "u2").await.unwrap(), Some((at, 2)));
        assert_eq!(welcome_of(&db, "g2", "u2").await.unwrap(), None);

        let pending = |db: SqlitePool| async move {
            pending_welcomes(&db, 2).await.unwrap().into_iter().map(|(g, u, _, n)| (g, u, n)).collect::<Vec<_>>()
        };
        assert_eq!(pending(db.clone()).await, [("g1".to_owned(), "u1".to_owned(), 1)], "u2 a tout reçu");
        // Lié entre-temps : plus de relance.
        link(&db, NewLink { guild: "g1", user: "u1", steam_id: "76561198000000001", verified: true, by: "u1" })
            .await
            .unwrap();
        assert!(pending(db.clone()).await.is_empty());
        // Accueil coupé sur le serveur : plus de relance non plus.
        unlink(&db, "g1", "u1").await.unwrap();
        record_welcome(&db, "g1", "u3", at).await.unwrap();
        save_config(&db, "g1", &Config { welcome: false, ..Config::default() }).await.unwrap();
        assert!(pending(db.clone()).await.is_empty());

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
