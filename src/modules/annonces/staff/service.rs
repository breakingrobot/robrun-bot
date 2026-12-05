//! Base des annonces du staff : historique de ce qui a été publié. Toute
//! requête est bornée au serveur (`"guildId"`).

use super::{Draft, Mention};
use crate::util::{ids::new_id, time::DbTime};
use anyhow::Result;
use sqlx::SqlitePool;

const COLUMNS: &str = r#""id", "guildId", "channelId", "messageId", "title", "text", "color", "imageUrl", "mention",
    "authorId", "postedAt""#;

/// Annonce du staff publiée.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct StaffAnnonce {
    pub id: String,
    #[sqlx(rename = "guildId")]
    pub guild_id: String,
    #[sqlx(rename = "channelId")]
    pub channel_id: String,
    #[sqlx(rename = "messageId")]
    pub message_id: String,
    pub title: String,
    pub text: String,
    pub color: i64,
    #[sqlx(rename = "imageUrl")]
    pub image_url: Option<String>,
    /// Code de [`Mention`] ; lu par [`StaffAnnonce::mention`].
    pub(super) mention: String,
    #[sqlx(rename = "authorId")]
    pub author_id: String,
    #[sqlx(rename = "postedAt")]
    pub posted_at: DbTime,
}

impl StaffAnnonce {
    pub fn mention(&self) -> Mention {
        Mention::from_code(&self.mention).unwrap_or_default()
    }

    pub fn message_url(&self) -> String {
        format!("https://discord.com/channels/{}/{}/{}", self.guild_id, self.channel_id, self.message_id)
    }
}

/// Message publié : où, par qui, quand.
pub struct Posted<'a> {
    pub channel_id: &'a str,
    pub message_id: &'a str,
    pub author_id: &'a str,
    pub at: DbTime,
}

impl StaffAnnonce {
    /// Annonce publiée, telle qu'elle sera gardée.
    pub fn new(guild: &str, draft: &Draft, posted: &Posted<'_>) -> Self {
        Self {
            id: new_id(),
            guild_id: guild.to_owned(),
            channel_id: posted.channel_id.to_owned(),
            message_id: posted.message_id.to_owned(),
            title: draft.title.clone(),
            text: draft.text.clone(),
            color: i64::from(draft.color),
            image_url: draft.image.clone(),
            mention: draft.mention.code(),
            author_id: posted.author_id.to_owned(),
            posted_at: posted.at,
        }
    }
}

/// Garde la trace d'une annonce publiée.
pub async fn insert(db: &SqlitePool, annonce: &StaffAnnonce) -> Result<()> {
    sqlx::query(
        r#"INSERT INTO "AnnonceStaff" ("id", "guildId", "channelId", "messageId", "title", "text", "color",
                                       "imageUrl", "mention", "authorId", "postedAt")
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
    )
    .bind(&annonce.id)
    .bind(&annonce.guild_id)
    .bind(&annonce.channel_id)
    .bind(&annonce.message_id)
    .bind(&annonce.title)
    .bind(&annonce.text)
    .bind(annonce.color)
    .bind(&annonce.image_url)
    .bind(&annonce.mention)
    .bind(&annonce.author_id)
    .bind(annonce.posted_at)
    .execute(db)
    .await?;
    Ok(())
}

/// Dernières annonces du staff, la plus récente d'abord.
pub async fn list(db: &SqlitePool, guild: &str, limit: i64) -> Result<Vec<StaffAnnonce>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {COLUMNS} FROM "AnnonceStaff" WHERE "guildId" = ? ORDER BY "postedAt" DESC, "id" DESC LIMIT ?"#
    )))
    .bind(guild)
    .bind(limit)
    .fetch_all(db)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::time::utc;
    use twilight_model::id::Id;

    async fn open() -> (std::path::PathBuf, SqlitePool) {
        let dir = std::env::temp_dir().join(format!("annonces-staff-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (dir, db)
    }

    async fn record(db: &SqlitePool, guild: &str, draft: &Draft, posted: &Posted<'_>) -> StaffAnnonce {
        let annonce = StaffAnnonce::new(guild, draft, posted);
        insert(db, &annonce).await.unwrap();
        annonce
    }

    fn posted(message_id: &str, at: DbTime) -> Posted<'_> {
        Posted { channel_id: "55", message_id, author_id: "46", at }
    }

    #[tokio::test]
    async fn published_announcements_are_kept_per_server_latest_first() {
        let (dir, db) = open().await;
        let first = Draft::parse("Op ce soir", "21 h", "", "", Mention::None).unwrap();
        let second = Draft::parse("Wipe", "Jeudi", "rouge", "https://a.fr/i.png", Mention::Role(Id::new(300))).unwrap();
        record(&db, "g1", &first, &posted("900", utc(2026, 12, 5, 18, 0, 0))).await;
        let saved = record(&db, "g1", &second, &posted("901", utc(2026, 12, 5, 19, 0, 0))).await;
        record(&db, "g2", &first, &posted("902", utc(2026, 12, 5, 20, 0, 0))).await;

        let listed = list(&db, "g1", 10).await.unwrap();
        assert_eq!(listed.iter().map(|a| a.title.as_str()).collect::<Vec<_>>(), ["Wipe", "Op ce soir"]);
        assert_eq!(listed[0], saved);
        assert_eq!(listed[0].color, 0xed_42_45);
        assert_eq!(listed[0].image_url.as_deref(), Some("https://a.fr/i.png"));
        assert_eq!(listed[0].mention(), Mention::Role(Id::new(300)));
        assert_eq!(listed[0].message_url(), "https://discord.com/channels/g1/55/901");
        assert_eq!(listed[1].mention(), Mention::None);
        assert_eq!(list(&db, "g1", 1).await.unwrap().len(), 1);
        assert_eq!(list(&db, "g2", 10).await.unwrap().len(), 1);
        std::fs::remove_dir_all(dir).ok();
    }
}
