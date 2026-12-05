//! Base des panneaux d'information : textes et salon de chaque panneau
//! (`InfoPanel`), rôle d'acceptation (`InfoSettings`), acceptations du
//! règlement (`InfoAcceptance`). Toujours borné au serveur.

use super::{Kind, Texts};
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

/// Panneau tel qu'enregistré (valeurs par défaut s'il n'a jamais été réglé).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Panel {
    pub kind: Kind,
    pub channel_id: Option<String>,
    pub message_id: Option<String>,
    pub title: Option<String>,
    pub body: Option<String>,
    pub image_url: Option<String>,
    pub footer: Option<String>,
    pub open: bool,
    pub updated_by: Option<String>,
    /// `None` : jamais réglé.
    pub updated_at: Option<DbTime>,
}

impl Panel {
    fn fresh(kind: Kind) -> Self {
        Self {
            kind,
            channel_id: None,
            message_id: None,
            title: None,
            body: None,
            image_url: None,
            footer: None,
            open: true,
            updated_by: None,
            updated_at: None,
        }
    }

    pub fn texts(&self) -> Texts {
        Texts {
            title: self.title.clone(),
            body: self.body.clone(),
            image_url: self.image_url.clone(),
            footer: self.footer.clone(),
            open: self.open,
        }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    kind: String,
    #[sqlx(rename = "channelId")]
    channel_id: Option<String>,
    #[sqlx(rename = "messageId")]
    message_id: Option<String>,
    title: Option<String>,
    body: Option<String>,
    #[sqlx(rename = "imageUrl")]
    image_url: Option<String>,
    footer: Option<String>,
    #[sqlx(rename = "isOpen")]
    open: bool,
    #[sqlx(rename = "updatedBy")]
    updated_by: Option<String>,
    #[sqlx(rename = "updatedAt")]
    updated_at: DbTime,
}

impl Row {
    fn panel(self) -> Option<Panel> {
        Some(Panel {
            kind: Kind::from_code(&self.kind)?,
            channel_id: self.channel_id,
            message_id: self.message_id,
            title: self.title,
            body: self.body,
            image_url: self.image_url,
            footer: self.footer,
            open: self.open,
            updated_by: self.updated_by,
            updated_at: Some(self.updated_at),
        })
    }
}

const COLUMNS: &str = r#""kind", "channelId", "messageId", "title", "body", "imageUrl", "footer", "isOpen", "updatedBy",
    "updatedAt""#;

pub async fn get(db: &SqlitePool, guild: &str, kind: Kind) -> Result<Panel> {
    let row: Option<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {COLUMNS} FROM "InfoPanel" WHERE "guildId" = ? AND "kind" = ?"#
    )))
    .bind(guild)
    .bind(kind.code())
    .fetch_optional(db)
    .await?;
    Ok(row.and_then(Row::panel).unwrap_or_else(|| Panel::fresh(kind)))
}

/// Les trois panneaux, dans l'ordre de [`Kind::ALL`].
pub async fn all(db: &SqlitePool, guild: &str) -> Result<Vec<Panel>> {
    let rows: Vec<Row> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!(r#"SELECT {COLUMNS} FROM "InfoPanel" WHERE "guildId" = ?"#)))
            .bind(guild)
            .fetch_all(db)
            .await?;
    let stored: Vec<Panel> = rows.into_iter().filter_map(Row::panel).collect();
    Ok(Kind::ALL
        .into_iter()
        .map(|kind| stored.iter().find(|p| p.kind == kind).cloned().unwrap_or_else(|| Panel::fresh(kind)))
        .collect())
}

/// Remplace les textes (déjà vérifiés) d'un panneau ; salon et message restent.
pub async fn save_texts(
    db: &SqlitePool,
    guild: &str,
    kind: Kind,
    texts: &Texts,
    by: &str,
    now: DbTime,
) -> Result<Panel> {
    sqlx::query(
        r#"INSERT INTO "InfoPanel" ("guildId", "kind", "title", "body", "imageUrl", "footer", "isOpen", "updatedBy",
                                    "updatedAt")
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
           ON CONFLICT ("guildId", "kind") DO UPDATE SET
               "title" = ?3, "body" = ?4, "imageUrl" = ?5, "footer" = ?6, "isOpen" = ?7, "updatedBy" = ?8,
               "updatedAt" = ?9"#,
    )
    .bind(guild)
    .bind(kind.code())
    .bind(&texts.title)
    .bind(&texts.body)
    .bind(&texts.image_url)
    .bind(&texts.footer)
    .bind(texts.open)
    .bind(by)
    .bind(now)
    .execute(db)
    .await?;
    get(db, guild, kind).await
}

/// Règle le salon d'un panneau. Un nouveau salon oublie l'ancien message.
pub async fn set_channel(db: &SqlitePool, guild: &str, kind: Kind, channel: &str, now: DbTime) -> Result<Panel> {
    sqlx::query(
        r#"INSERT INTO "InfoPanel" ("guildId", "kind", "channelId", "updatedAt") VALUES (?1, ?2, ?3, ?4)
           ON CONFLICT ("guildId", "kind") DO UPDATE SET
               "messageId" = CASE WHEN ?3 IS NOT "InfoPanel"."channelId"
                                  THEN NULL ELSE "InfoPanel"."messageId" END,
               "channelId" = ?3"#,
    )
    .bind(guild)
    .bind(kind.code())
    .bind(channel)
    .bind(now)
    .execute(db)
    .await?;
    get(db, guild, kind).await
}

pub async fn set_message(db: &SqlitePool, guild: &str, kind: Kind, message_id: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "InfoPanel" SET "messageId" = ? WHERE "guildId" = ? AND "kind" = ?"#)
        .bind(message_id)
        .bind(guild)
        .bind(kind.code())
        .execute(db)
        .await?;
    Ok(())
}

/// Rôle posé par « J'accepte » ; `None` : aucun rôle posé.
pub async fn accept_role(db: &SqlitePool, guild: &str) -> Result<Option<String>> {
    let row: Option<(Option<String>,)> =
        sqlx::query_as(r#"SELECT "acceptRoleId" FROM "InfoSettings" WHERE "guildId" = ?"#)
            .bind(guild)
            .fetch_optional(db)
            .await?;
    Ok(row.and_then(|(role,)| role))
}

pub async fn set_accept_role(db: &SqlitePool, guild: &str, role: Option<&str>, now: DbTime) -> Result<()> {
    sqlx::query(
        r#"INSERT INTO "InfoSettings" ("guildId", "acceptRoleId", "updatedAt") VALUES (?1, ?2, ?3)
           ON CONFLICT ("guildId") DO UPDATE SET "acceptRoleId" = ?2, "updatedAt" = ?3"#,
    )
    .bind(guild)
    .bind(role)
    .bind(now)
    .execute(db)
    .await?;
    Ok(())
}

/// Résultat de « J'accepte ».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accepted {
    New,
    /// Déjà accepté, à cette date.
    Already(DbTime),
}

/// Note l'acceptation du règlement ; la première date reste.
pub async fn accept(db: &SqlitePool, guild: &str, user: &str, now: DbTime) -> Result<Accepted> {
    let inserted = sqlx::query(
        r#"INSERT INTO "InfoAcceptance" ("guildId", "userId", "acceptedAt") VALUES (?, ?, ?)
           ON CONFLICT ("guildId", "userId") DO NOTHING"#,
    )
    .bind(guild)
    .bind(user)
    .bind(now)
    .execute(db)
    .await?
    .rows_affected();
    if inserted > 0 {
        return Ok(Accepted::New);
    }
    let (at,): (DbTime,) =
        sqlx::query_as(r#"SELECT "acceptedAt" FROM "InfoAcceptance" WHERE "guildId" = ? AND "userId" = ?"#)
            .bind(guild)
            .bind(user)
            .fetch_one(db)
            .await?;
    Ok(Accepted::Already(at))
}

/// Note l'acceptation seulement pour un membre du clan : rien n'est enregistré
/// au nom de quelqu'un d'extérieur (`None`). Devenu membre, il reclique.
pub async fn note_acceptance(
    db: &SqlitePool,
    guild: &str,
    user: &str,
    member: bool,
    now: DbTime,
) -> Result<Option<Accepted>> {
    if !member {
        return Ok(None);
    }
    accept(db, guild, user, now).await.map(Some)
}

/// Une acceptation du règlement.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Acceptance {
    #[sqlx(rename = "userId")]
    pub user_id: String,
    #[sqlx(rename = "acceptedAt")]
    pub accepted_at: DbTime,
}

/// Nombre d'acceptations et les `limit` plus récentes.
pub async fn acceptances(db: &SqlitePool, guild: &str, limit: i64) -> Result<(i64, Vec<Acceptance>)> {
    let (total,): (i64,) = sqlx::query_as(r#"SELECT COUNT(*) FROM "InfoAcceptance" WHERE "guildId" = ?"#)
        .bind(guild)
        .fetch_one(db)
        .await?;
    let recent = sqlx::query_as(
        r#"SELECT "userId", "acceptedAt" FROM "InfoAcceptance" WHERE "guildId" = ?
           ORDER BY "acceptedAt" DESC, "userId" LIMIT ?"#,
    )
    .bind(guild)
    .bind(limit)
    .fetch_all(db)
    .await?;
    Ok((total, recent))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::infos::{Kind, Texts};

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("infos-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    fn at(day: i8) -> DbTime {
        crate::util::time::utc(2026, 12, day, 18, 0, 0)
    }

    #[tokio::test]
    async fn a_panel_never_set_reads_as_defaults_and_keeps_its_texts_per_guild() {
        let (db, dir) = temp_db().await;
        let fresh = get(&db, "g1", Kind::Reglement).await.unwrap();
        assert_eq!((fresh.texts(), fresh.channel_id, fresh.updated_by), (Texts::default(), None, None));
        let all = all(&db, "g1").await.unwrap();
        assert_eq!(all.iter().map(|p| p.kind).collect::<Vec<_>>(), Kind::ALL);

        let texts = Texts {
            title: Some("Règles".into()),
            body: Some("Respect.".into()),
            image_url: Some("https://cdn.example.org/a.png".into()),
            footer: None,
            open: true,
        };
        let saved = save_texts(&db, "g1", Kind::Reglement, &texts, "46", at(2)).await.unwrap();
        assert_eq!((saved.texts(), saved.updated_by.as_deref()), (texts.clone(), Some("46")));
        // Un nouvel enregistrement remplace tout, champs vidés compris ; le recrutement se ferme.
        let closed = Texts { open: false, ..Texts::default() };
        let saved = save_texts(&db, "g1", Kind::Recrutement, &closed, "46", at(3)).await.unwrap();
        assert!(!saved.texts().open);
        assert_eq!(
            get(&db, "g1", Kind::Reglement).await.unwrap().texts(),
            texts,
            "les autres panneaux gardent les leurs"
        );
        assert_eq!(get(&db, "g2", Kind::Reglement).await.unwrap().texts(), Texts::default());
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_new_channel_forgets_the_old_message_but_keeps_the_texts() {
        let (db, dir) = temp_db().await;
        let texts = Texts { body: Some("Respect.".into()), ..Texts::default() };
        save_texts(&db, "g1", Kind::Aide, &texts, "46", at(2)).await.unwrap();
        set_channel(&db, "g1", Kind::Aide, "10", at(2)).await.unwrap();
        set_message(&db, "g1", Kind::Aide, "99").await.unwrap();
        let same = set_channel(&db, "g1", Kind::Aide, "10", at(3)).await.unwrap();
        assert_eq!(same.message_id.as_deref(), Some("99"));
        let moved = set_channel(&db, "g1", Kind::Aide, "11", at(3)).await.unwrap();
        assert_eq!((moved.channel_id.as_deref(), moved.message_id.as_deref()), (Some("11"), None));
        assert_eq!(moved.texts(), texts);
        assert_eq!(get(&db, "g1", Kind::Reglement).await.unwrap().channel_id, None);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn the_acceptance_role_is_set_and_removed() {
        let (db, dir) = temp_db().await;
        assert_eq!(accept_role(&db, "g1").await.unwrap(), None);
        set_accept_role(&db, "g1", Some("500"), at(2)).await.unwrap();
        assert_eq!(accept_role(&db, "g1").await.unwrap().as_deref(), Some("500"));
        assert_eq!(accept_role(&db, "g2").await.unwrap(), None);
        set_accept_role(&db, "g1", None, at(3)).await.unwrap();
        assert_eq!(accept_role(&db, "g1").await.unwrap(), None);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn an_acceptance_is_noted_once_with_its_date() {
        let (db, dir) = temp_db().await;
        assert_eq!(accept(&db, "g1", "u1", at(2)).await.unwrap(), Accepted::New);
        assert_eq!(accept(&db, "g1", "u1", at(4)).await.unwrap(), Accepted::Already(at(2)), "la première date reste");
        accept(&db, "g1", "u2", at(3)).await.unwrap();
        accept(&db, "g2", "u3", at(3)).await.unwrap();
        let (total, recent) = acceptances(&db, "g1", 1).await.unwrap();
        assert_eq!(total, 2);
        assert_eq!(recent, vec![Acceptance { user_id: "u2".into(), accepted_at: at(3) }], "les plus récentes d'abord");
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn nothing_is_written_for_someone_outside_the_clan() {
        let (db, dir) = temp_db().await;
        assert_eq!(note_acceptance(&db, "g1", "u9", false, at(2)).await.unwrap(), None);
        assert_eq!(acceptances(&db, "g1", 10).await.unwrap(), (0, Vec::new()));
        // Devenu membre, il reclique : sa date est notée.
        assert_eq!(note_acceptance(&db, "g1", "u9", true, at(3)).await.unwrap(), Some(Accepted::New));
        assert_eq!(acceptances(&db, "g1", 10).await.unwrap().0, 1);
        std::fs::remove_dir_all(dir).ok();
    }
}
