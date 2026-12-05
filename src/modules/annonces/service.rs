//! Base des annonces : annonces Steam connues de chaque serveur, publication,
//! résumé. Toute requête est bornée au serveur (`"guildId"`).

use super::{Fate, fate, source::Item};
use crate::util::{ids::new_id, time::DbTime};
use anyhow::Result;
use sqlx::SqlitePool;

const COLUMNS: &str = r#""id", "guildId", "gid", "title", "url", "author", "contents", "publishedAt", "status",
    "channelId", "messageId", "postedAt", "summary", "summaryById", "summaryAt""#;

/// Où en est une annonce.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    ToPublish,
    Published,
    /// Gardée dans l'historique, sans message.
    History,
}

impl Status {
    pub fn code(self) -> &'static str {
        match self {
            Self::ToPublish => "A_PUBLIER",
            Self::Published => "PUBLIEE",
            Self::History => "HISTORIQUE",
        }
    }

    fn from_code(code: &str) -> Self {
        match code {
            "A_PUBLIER" => Self::ToPublish,
            "PUBLIEE" => Self::Published,
            _ => Self::History,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Annonce {
    pub id: String,
    #[sqlx(rename = "guildId")]
    pub guild_id: String,
    pub gid: String,
    pub title: String,
    pub url: String,
    pub author: String,
    /// BBCode Steam.
    pub contents: String,
    #[sqlx(rename = "publishedAt")]
    pub published_at: DbTime,
    /// Code de [`Status`] ; lu par [`Annonce::status`].
    pub(super) status: String,
    #[sqlx(rename = "channelId")]
    pub channel_id: Option<String>,
    #[sqlx(rename = "messageId")]
    pub message_id: Option<String>,
    #[sqlx(rename = "postedAt")]
    pub posted_at: Option<DbTime>,
    pub summary: Option<String>,
    #[sqlx(rename = "summaryById")]
    pub summary_by: Option<String>,
    #[sqlx(rename = "summaryAt")]
    pub summary_at: Option<DbTime>,
}

impl Annonce {
    pub fn status(&self) -> Status {
        Status::from_code(&self.status)
    }

    /// Lien vers le message publié.
    pub fn message_url(&self) -> Option<String> {
        match (&self.channel_id, &self.message_id) {
            (Some(channel), Some(message)) => {
                Some(format!("https://discord.com/channels/{}/{channel}/{message}", self.guild_id))
            }
            _ => None,
        }
    }
}

/// Enregistre les annonces que le serveur ne connaît pas encore (les autres
/// sont ignorées : jamais de doublon) ; renvoie le nombre de nouvelles.
pub async fn record(db: &SqlitePool, guild: &str, items: &[Item], enabled_at: DbTime, now: DbTime) -> Result<usize> {
    let mut added = 0;
    for item in items {
        let status = match fate(item.published_at, enabled_at, now) {
            Fate::Publish => Status::ToPublish,
            Fate::History => Status::History,
        };
        let done = sqlx::query(
            r#"INSERT INTO "Annonce" ("id", "guildId", "gid", "title", "url", "author", "contents", "publishedAt",
                                      "fetchedAt", "status")
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
               ON CONFLICT ("guildId", "gid") DO NOTHING"#,
        )
        .bind(new_id())
        .bind(guild)
        .bind(&item.gid)
        .bind(&item.title)
        .bind(&item.url)
        .bind(&item.author)
        .bind(&item.contents)
        .bind(item.published_at)
        .bind(now)
        .bind(status.code())
        .execute(db)
        .await?;
        added += usize::try_from(done.rows_affected()).unwrap_or(0);
    }
    Ok(added)
}

/// Annonces à publier, la plus ancienne d'abord. Celles qui ne passent plus la
/// règle de publication (en attente depuis trop longtemps parce que Discord
/// refusait, ou antérieures à un nouveau réglage du salon) passent à l'historique.
pub async fn pending(db: &SqlitePool, guild: &str, enabled_at: DbTime, now: DbTime) -> Result<Vec<Annonce>> {
    let waiting: Vec<(String, DbTime)> =
        sqlx::query_as(r#"SELECT "id", "publishedAt" FROM "Annonce" WHERE "guildId" = ? AND "status" = ?"#)
            .bind(guild)
            .bind(Status::ToPublish.code())
            .fetch_all(db)
            .await?;
    for (id, published_at) in waiting {
        if fate(published_at, enabled_at, now) == Fate::History {
            sqlx::query(r#"UPDATE "Annonce" SET "status" = ? WHERE "guildId" = ? AND "id" = ? AND "status" = ?"#)
                .bind(Status::History.code())
                .bind(guild)
                .bind(&id)
                .bind(Status::ToPublish.code())
                .execute(db)
                .await?;
        }
    }
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {COLUMNS} FROM "Annonce" WHERE "guildId" = ? AND "status" = ? ORDER BY "publishedAt", "gid""#
    )))
    .bind(guild)
    .bind(Status::ToPublish.code())
    .fetch_all(db)
    .await?)
}

/// Réserve la publication d'une annonce dans un salon : `false` si elle est
/// déjà publiée (deux passages en même temps ne la publient qu'une fois).
pub async fn claim(db: &SqlitePool, guild: &str, id: &str, channel: &str, now: DbTime) -> Result<bool> {
    let done = sqlx::query(
        r#"UPDATE "Annonce" SET "status" = ?, "channelId" = ?, "postedAt" = ?
           WHERE "guildId" = ? AND "id" = ? AND "status" = ?"#,
    )
    .bind(Status::Published.code())
    .bind(channel)
    .bind(now)
    .bind(guild)
    .bind(id)
    .bind(Status::ToPublish.code())
    .execute(db)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Discord a refusé le message : l'annonce sera retentée au prochain passage.
pub async fn release(db: &SqlitePool, guild: &str, id: &str) -> Result<()> {
    sqlx::query(
        r#"UPDATE "Annonce" SET "status" = ?, "channelId" = NULL, "postedAt" = NULL
           WHERE "guildId" = ? AND "id" = ? AND "messageId" IS NULL"#,
    )
    .bind(Status::ToPublish.code())
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_message(db: &SqlitePool, guild: &str, id: &str, message: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "Annonce" SET "messageId" = ? WHERE "guildId" = ? AND "id" = ?"#)
        .bind(message)
        .bind(guild)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn get(db: &SqlitePool, guild: &str, id: &str) -> Result<Option<Annonce>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {COLUMNS} FROM "Annonce" WHERE "guildId" = ? AND "id" = ?"#
    )))
    .bind(guild)
    .bind(id)
    .fetch_optional(db)
    .await?)
}

/// Historique, la plus récente d'abord.
pub async fn list(db: &SqlitePool, guild: &str, limit: i64) -> Result<Vec<Annonce>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {COLUMNS} FROM "Annonce" WHERE "guildId" = ? ORDER BY "publishedAt" DESC, "gid" DESC LIMIT ?"#
    )))
    .bind(guild)
    .bind(limit)
    .fetch_all(db)
    .await?)
}

/// Pose (ou retire, avec `None`) le résumé d'une annonce ; `None` si elle est inconnue.
pub async fn set_summary(
    db: &SqlitePool,
    guild: &str,
    id: &str,
    summary: Option<&str>,
    by: &str,
    now: DbTime,
) -> Result<Option<Annonce>> {
    sqlx::query(
        r#"UPDATE "Annonce" SET "summary" = ?1,
               "summaryById" = CASE WHEN ?1 IS NULL THEN NULL ELSE ?2 END,
               "summaryAt" = CASE WHEN ?1 IS NULL THEN NULL ELSE ?3 END
           WHERE "guildId" = ?4 AND "id" = ?5"#,
    )
    .bind(summary)
    .bind(by)
    .bind(now)
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?;
    get(db, guild, id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::time::utc;

    fn item(gid: &str, published_at: DbTime) -> Item {
        Item {
            gid: gid.to_owned(),
            title: format!("Patch {gid}"),
            url: format!("https://store.steampowered.com/news/{gid}"),
            author: "Kefir".to_owned(),
            contents: "[b]Fixes[/b]".to_owned(),
            published_at,
        }
    }

    async fn open() -> (std::path::PathBuf, SqlitePool) {
        let dir = std::env::temp_dir().join(format!("annonces-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (dir, db)
    }

    #[tokio::test]
    async fn an_announcement_enters_once_and_old_ones_only_go_to_history() {
        let (dir, db) = open().await;
        let enabled = utc(2026, 12, 5, 20, 0, 0);
        let items = [item("old", utc(2026, 11, 20, 10, 0, 0)), item("new", utc(2026, 12, 5, 10, 0, 0))];
        assert_eq!(record(&db, "g1", &items, enabled, enabled).await.unwrap(), 2);
        // Steam renvoie les mêmes annonces au passage suivant : rien de neuf.
        assert_eq!(record(&db, "g1", &items, enabled, enabled).await.unwrap(), 0);
        let waiting = pending(&db, "g1", enabled, enabled).await.unwrap();
        assert_eq!(waiting.iter().map(|a| a.gid.as_str()).collect::<Vec<_>>(), ["new"]);
        let listed = list(&db, "g1", 10).await.unwrap();
        assert_eq!(
            listed.iter().map(|a| (a.gid.as_str(), a.status())).collect::<Vec<_>>(),
            [("new", Status::ToPublish), ("old", Status::History)]
        );
        // Un autre serveur a son propre historique.
        assert_eq!(record(&db, "g2", &items[..1], enabled, enabled).await.unwrap(), 1);
        assert!(get(&db, "g2", &waiting[0].id).await.unwrap().is_none());
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn an_announcement_is_published_once_even_when_two_passes_race() {
        let (dir, db) = open().await;
        let now = utc(2026, 12, 5, 20, 0, 0);
        record(&db, "g1", &[item("a", now)], now, now).await.unwrap();
        let id = pending(&db, "g1", now, now).await.unwrap()[0].id.clone();
        assert!(claim(&db, "g1", &id, "10", now).await.unwrap());
        assert!(!claim(&db, "g1", &id, "10", now).await.unwrap(), "déjà réservée");
        assert!(pending(&db, "g1", now, now).await.unwrap().is_empty());
        // Discord refuse : retentée au passage suivant.
        release(&db, "g1", &id).await.unwrap();
        assert_eq!(pending(&db, "g1", now, now).await.unwrap().len(), 1);
        assert!(claim(&db, "g1", &id, "10", now).await.unwrap());
        set_message(&db, "g1", &id, "99").await.unwrap();
        release(&db, "g1", &id).await.unwrap();
        let posted = get(&db, "g1", &id).await.unwrap().unwrap();
        assert_eq!(posted.status(), Status::Published, "publiée : plus rien à retenter");
        assert_eq!(posted.message_url().as_deref(), Some("https://discord.com/channels/g1/10/99"));
        // Une annonce en attente depuis plus de 7 jours n'est plus publiée.
        record(&db, "g1", &[item("b", now)], now, now).await.unwrap();
        assert!(pending(&db, "g1", now, utc(2026, 12, 13, 20, 0, 0)).await.unwrap().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn stopping_then_restarting_the_channel_does_not_publish_old_waiting_ones() {
        let (dir, db) = open().await;
        let day1 = utc(2026, 12, 5, 20, 0, 0);
        record(&db, "g1", &[item("a", day1)], day1, day1).await.unwrap();
        // Discord refusait ; le salon est arrêté puis réglé à nouveau trois jours plus tard.
        let day4 = utc(2026, 12, 8, 20, 0, 0);
        assert!(pending(&db, "g1", day4, day4).await.unwrap().is_empty());
        assert_eq!(list(&db, "g1", 1).await.unwrap()[0].status(), Status::History);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_lead_writes_then_removes_a_summary() {
        let (dir, db) = open().await;
        let now = utc(2026, 12, 5, 20, 0, 0);
        record(&db, "g1", &[item("a", now)], now, now).await.unwrap();
        let id = list(&db, "g1", 1).await.unwrap()[0].id.clone();
        let summed = set_summary(&db, "g1", &id, Some("Raids rééquilibrés."), "45", now).await.unwrap().unwrap();
        assert_eq!(
            (summed.summary.as_deref(), summed.summary_by.as_deref(), summed.summary_at),
            (Some("Raids rééquilibrés."), Some("45"), Some(now))
        );
        let cleared = set_summary(&db, "g1", &id, None, "45", now).await.unwrap().unwrap();
        assert_eq!((cleared.summary, cleared.summary_by, cleared.summary_at), (None, None, None));
        assert!(set_summary(&db, "g2", &id, Some("x"), "45", now).await.unwrap().is_none(), "borné au serveur");
        std::fs::remove_dir_all(dir).ok();
    }
}
