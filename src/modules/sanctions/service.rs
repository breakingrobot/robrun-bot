//! Base des sanctions : avertissements, notes, levées, rôle Modo. Toute requête
//! est bornée au serveur (`"guildId"`).

use super::Kind;
use crate::util::{ids::new_id, time::DbTime};
use anyhow::Result;
use sqlx::SqlitePool;

const COLUMNS: &str = r#""id", "guildId", "userId", "userName", "kind", "reason", "authorId", "authorName",
    "createdAt", "notified", "liftedAt", "liftedById", "liftedByName", "liftReason""#;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Sanction {
    pub id: String,
    #[sqlx(rename = "guildId")]
    pub guild_id: String,
    #[sqlx(rename = "userId")]
    pub user_id: String,
    #[sqlx(rename = "userName")]
    pub user_name: String,
    #[sqlx(rename = "kind")]
    pub kind_code: String,
    pub reason: String,
    #[sqlx(rename = "authorId")]
    pub author_id: String,
    #[sqlx(rename = "authorName")]
    pub author_name: String,
    #[sqlx(rename = "createdAt")]
    pub created_at: DbTime,
    /// Message privé de l'avertissement : remis, refusé, ou pas envoyé (`None`).
    pub notified: Option<bool>,
    #[sqlx(rename = "liftedAt")]
    pub lifted_at: Option<DbTime>,
    #[sqlx(rename = "liftedById")]
    pub lifted_by_id: Option<String>,
    #[sqlx(rename = "liftedByName")]
    pub lifted_by_name: Option<String>,
    #[sqlx(rename = "liftReason")]
    pub lift_reason: Option<String>,
}

impl Sanction {
    /// Nature ; une valeur inconnue en base compte comme une note (jamais montrée au membre).
    pub fn kind(&self) -> Kind {
        Kind::from_code(&self.kind_code).unwrap_or(Kind::Note)
    }

    #[cfg(test)]
    pub fn sample(id: &str, user_id: &str, kind: Kind) -> Self {
        Self {
            id: id.to_owned(),
            guild_id: "g1".to_owned(),
            user_id: user_id.to_owned(),
            user_name: "Elodie".to_owned(),
            kind_code: kind.code().to_owned(),
            reason: "Insultes en vocal".to_owned(),
            author_id: "u9".to_owned(),
            author_name: "Lina".to_owned(),
            created_at: DbTime::now(),
            notified: None,
            lifted_at: None,
            lifted_by_id: None,
            lifted_by_name: None,
            lift_reason: None,
        }
    }
}

/// Personne (identifiant, nom affiché à cet instant).
#[derive(Clone, Copy, Debug)]
pub struct Person<'a> {
    pub id: &'a str,
    pub name: &'a str,
}

/// Sanction à enregistrer ; le motif est déjà vérifié (`clean_reason`).
#[derive(Clone, Copy, Debug)]
pub struct NewSanction<'a> {
    pub target: Person<'a>,
    pub kind: Kind,
    pub reason: &'a str,
    pub author: Person<'a>,
}

pub async fn create(db: &SqlitePool, guild: &str, new: &NewSanction<'_>, now: DbTime) -> Result<Sanction> {
    let id = new_id();
    sqlx::query(
        r#"INSERT INTO "Sanction" ("id", "guildId", "userId", "userName", "kind", "reason", "authorId", "authorName",
                                   "createdAt")
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
    )
    .bind(&id)
    .bind(guild)
    .bind(new.target.id)
    .bind(new.target.name)
    .bind(new.kind.code())
    .bind(new.reason)
    .bind(new.author.id)
    .bind(new.author.name)
    .bind(now)
    .execute(db)
    .await?;
    get(db, guild, &id).await?.ok_or_else(|| anyhow::anyhow!("sanction enregistrée introuvable"))
}

pub async fn get(db: &SqlitePool, guild: &str, id: &str) -> Result<Option<Sanction>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {COLUMNS} FROM "Sanction" WHERE "guildId" = ? AND "id" = ?"#
    )))
    .bind(guild)
    .bind(id)
    .fetch_optional(db)
    .await?)
}

/// Retient si le message privé d'un avertissement a été remis.
pub async fn set_notified(db: &SqlitePool, guild: &str, id: &str, delivered: bool) -> Result<()> {
    sqlx::query(r#"UPDATE "Sanction" SET "notified" = ? WHERE "guildId" = ? AND "id" = ?"#)
        .bind(delivered)
        .bind(guild)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Sanctions du serveur, ou d'un membre, des plus récentes aux plus anciennes.
pub async fn list(db: &SqlitePool, guild: &str, user: Option<&str>, limit: i64) -> Result<Vec<Sanction>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {COLUMNS} FROM "Sanction"
           WHERE "guildId" = ?1 AND (?2 IS NULL OR "userId" = ?2)
           ORDER BY "createdAt" DESC, "id" DESC LIMIT ?3"#
    )))
    .bind(guild)
    .bind(user)
    .bind(limit)
    .fetch_all(db)
    .await?)
}

/// Sanctions encore actives (autocomplétion de la levée), les plus récentes d'abord.
pub async fn active(db: &SqlitePool, guild: &str, limit: i64) -> Result<Vec<Sanction>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {COLUMNS} FROM "Sanction" WHERE "guildId" = ? AND "liftedAt" IS NULL
           ORDER BY "createdAt" DESC, "id" DESC LIMIT ?"#
    )))
    .bind(guild)
    .bind(limit)
    .fetch_all(db)
    .await?)
}

/// Lève une sanction active. `None` : introuvable sur ce serveur, ou déjà levée
/// (deux levées simultanées : une seule passe).
pub async fn lift(
    db: &SqlitePool,
    guild: &str,
    id: &str,
    by: Person<'_>,
    reason: Option<&str>,
    now: DbTime,
) -> Result<Option<Sanction>> {
    let done = sqlx::query(
        r#"UPDATE "Sanction" SET "liftedAt" = ?, "liftedById" = ?, "liftedByName" = ?, "liftReason" = ?
           WHERE "guildId" = ? AND "id" = ? AND "liftedAt" IS NULL"#,
    )
    .bind(now)
    .bind(by.id)
    .bind(by.name)
    .bind(reason)
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Ok(None);
    }
    get(db, guild, id).await
}

/// Décompte par membre sanctionné, du plus récemment sanctionné au plus ancien.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct MemberTally {
    #[sqlx(rename = "userId")]
    pub user_id: String,
    /// Nom lors de la dernière sanction.
    #[sqlx(rename = "userName")]
    pub user_name: String,
    #[sqlx(rename = "activeWarnings")]
    pub active_warnings: i64,
    pub notes: i64,
    pub lifted: i64,
    #[sqlx(rename = "lastAt")]
    pub last_at: DbTime,
}

pub async fn tallies(db: &SqlitePool, guild: &str) -> Result<Vec<MemberTally>> {
    Ok(sqlx::query_as(
        r#"SELECT s."userId",
                  (SELECT l."userName" FROM "Sanction" l WHERE l."guildId" = s."guildId" AND l."userId" = s."userId"
                   ORDER BY l."createdAt" DESC, l."id" DESC LIMIT 1) AS "userName",
                  SUM(s."liftedAt" IS NULL AND s."kind" = 'avertissement') AS "activeWarnings",
                  SUM(s."liftedAt" IS NULL AND s."kind" <> 'avertissement') AS "notes",
                  SUM(s."liftedAt" IS NOT NULL) AS "lifted",
                  MAX(s."createdAt") AS "lastAt"
           FROM "Sanction" s WHERE s."guildId" = ?
           GROUP BY s."guildId", s."userId"
           ORDER BY "lastAt" DESC, s."userId""#,
    )
    .bind(guild)
    .fetch_all(db)
    .await?)
}

/// Décompte d'un membre, sur tout son historique.
pub async fn tally_of(db: &SqlitePool, guild: &str, user: &str) -> Result<super::Tally> {
    let (active_warnings, notes, lifted): (i64, i64, i64) = sqlx::query_as(
        r#"SELECT COALESCE(SUM("liftedAt" IS NULL AND "kind" = 'avertissement'), 0),
                  COALESCE(SUM("liftedAt" IS NULL AND "kind" <> 'avertissement'), 0),
                  COALESCE(SUM("liftedAt" IS NOT NULL), 0)
           FROM "Sanction" WHERE "guildId" = ? AND "userId" = ?"#,
    )
    .bind(guild)
    .bind(user)
    .fetch_one(db)
    .await?;
    let count = |n: i64| usize::try_from(n).unwrap_or_default();
    Ok(super::Tally { active_warnings: count(active_warnings), notes: count(notes), lifted: count(lifted) })
}

/// Rôle Modo du serveur.
pub async fn modo_role(db: &SqlitePool, guild: &str) -> Result<Option<String>> {
    let row: Option<(Option<String>,)> =
        sqlx::query_as(r#"SELECT "modoRoleId" FROM "SanctionConfig" WHERE "guildId" = ?"#)
            .bind(guild)
            .fetch_optional(db)
            .await?;
    Ok(row.and_then(|(role,)| role))
}

/// `None` retire le rôle Modo : seuls les niveaux comptent.
pub async fn set_modo_role(db: &SqlitePool, guild: &str, role: Option<&str>, now: DbTime) -> Result<()> {
    sqlx::query(
        r#"INSERT INTO "SanctionConfig" ("guildId", "modoRoleId", "updatedAt") VALUES (?, ?, ?)
           ON CONFLICT ("guildId") DO UPDATE SET "modoRoleId" = excluded."modoRoleId", "updatedAt" = excluded."updatedAt""#,
    )
    .bind(guild)
    .bind(role)
    .bind(now)
    .execute(db)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::time::utc;

    async fn db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("sanctions-test-{}", uuid::Uuid::new_v4()));
        (crate::db::open_main(&dir.join("bot.db")).await.unwrap(), dir)
    }

    const LINA: Person = Person { id: "45", name: "Lina" };

    fn new<'a>(user: &'a str, kind: Kind) -> NewSanction<'a> {
        NewSanction { target: Person { id: user, name: "Elodie" }, kind, reason: "Insultes en vocal", author: LINA }
    }

    #[tokio::test]
    async fn sanctions_are_recorded_listed_and_bounded_to_the_server() {
        let (db, dir) = db().await;
        let first = create(&db, "g1", &new("42", Kind::Warning), utc(2026, 12, 1, 20, 0, 0)).await.unwrap();
        let note = create(&db, "g1", &new("42", Kind::Note), utc(2026, 12, 2, 20, 0, 0)).await.unwrap();
        create(&db, "g1", &new("43", Kind::Warning), utc(2026, 12, 3, 20, 0, 0)).await.unwrap();
        create(&db, "g2", &new("42", Kind::Warning), utc(2026, 12, 4, 20, 0, 0)).await.unwrap();
        assert_eq!((first.kind(), first.author_name.as_str(), first.notified), (Kind::Warning, "Lina", None));

        let mine: Vec<_> = list(&db, "g1", Some("42"), 50).await.unwrap().into_iter().map(|s| s.id).collect();
        assert_eq!(mine, vec![note.id.clone(), first.id.clone()], "plus récentes d'abord, serveur seul");
        assert_eq!(list(&db, "g1", None, 50).await.unwrap().len(), 3);
        assert_eq!(list(&db, "g1", None, 1).await.unwrap().len(), 1);
        assert_eq!(get(&db, "g2", &first.id).await.unwrap(), None, "identifiant d'un autre serveur");

        set_notified(&db, "g1", &first.id, false).await.unwrap();
        assert_eq!(get(&db, "g1", &first.id).await.unwrap().unwrap().notified, Some(false));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_lift_keeps_the_sanction_and_passes_once() {
        let (db, dir) = db().await;
        let warning = create(&db, "g1", &new("42", Kind::Warning), DbTime::now()).await.unwrap();
        let marc = Person { id: "46", name: "Marc" };
        assert_eq!(lift(&db, "g2", &warning.id, marc, None, DbTime::now()).await.unwrap(), None, "autre serveur");
        let lifted = lift(&db, "g1", &warning.id, marc, Some("Erreur"), DbTime::now()).await.unwrap().unwrap();
        assert!(lifted.lifted_at.is_some());
        assert_eq!((lifted.lifted_by_name.as_deref(), lifted.lift_reason.as_deref()), (Some("Marc"), Some("Erreur")));
        assert_eq!(lift(&db, "g1", &warning.id, LINA, None, DbTime::now()).await.unwrap(), None, "déjà levée");
        assert_eq!(list(&db, "g1", Some("42"), 10).await.unwrap().len(), 1, "rien n'est effacé");
        assert!(active(&db, "g1", 10).await.unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn tallies_count_per_member() {
        let (db, dir) = db().await;
        let warning = create(&db, "g1", &new("42", Kind::Warning), utc(2026, 12, 1, 20, 0, 0)).await.unwrap();
        create(&db, "g1", &new("42", Kind::Warning), utc(2026, 12, 2, 20, 0, 0)).await.unwrap();
        create(&db, "g1", &new("42", Kind::Note), utc(2026, 12, 3, 20, 0, 0)).await.unwrap();
        let renamed = NewSanction { target: Person { id: "43", name: "Bruno" }, ..new("43", Kind::Note) };
        create(&db, "g1", &renamed, utc(2026, 11, 1, 20, 0, 0)).await.unwrap();
        create(&db, "g2", &new("42", Kind::Warning), DbTime::now()).await.unwrap();
        lift(&db, "g1", &warning.id, LINA, None, DbTime::now()).await.unwrap();

        let counted = tallies(&db, "g1").await.unwrap();
        let rows: Vec<_> = counted.iter().map(|t| (t.user_id.as_str(), t.active_warnings, t.notes, t.lifted)).collect();
        assert_eq!(rows, vec![("42", 1, 1, 1), ("43", 0, 1, 0)]);
        assert_eq!(counted[1].user_name, "Bruno");
        let elodie = tally_of(&db, "g1", "42").await.unwrap();
        assert_eq!(elodie, super::super::Tally { active_warnings: 1, notes: 1, lifted: 1 });
        assert_eq!(tally_of(&db, "g1", "99").await.unwrap(), super::super::Tally::default());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn the_modo_role_round_trips() {
        let (db, dir) = db().await;
        assert_eq!(modo_role(&db, "g1").await.unwrap(), None);
        set_modo_role(&db, "g1", Some("900"), DbTime::now()).await.unwrap();
        assert_eq!(modo_role(&db, "g1").await.unwrap().as_deref(), Some("900"));
        assert_eq!(modo_role(&db, "g2").await.unwrap(), None);
        set_modo_role(&db, "g1", None, DbTime::now()).await.unwrap();
        assert_eq!(modo_role(&db, "g1").await.unwrap(), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
