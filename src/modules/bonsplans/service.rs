//! Base des bons plans : propositions, décisions du staff, votes.
//! Toute requête est bornée au serveur (`"guildId"`).

use super::{Category, Draft, Status};
use crate::util::{ids::new_id, time::DbTime};
use anyhow::Result;
use sqlx::SqlitePool;
use std::collections::HashSet;

const COLUMNS: &str = r#"p."id", p."guildId", p."title", p."body", p."category", p."link", p."status",
    p."authorId", p."createdAt", p."reviewedById", p."reviewedAt", p."reviewNote",
    (SELECT COUNT(*) FROM "BonPlanVote" v WHERE v."planId" = p."id") AS "votes""#;

/// Classement : les validés par votes puis par date de validation ; les autres du plus ancien au plus récent.
const ORDER: &str = r#"ORDER BY CASE WHEN p."status" = 'VALIDE' THEN 0 ELSE 1 END,
    CASE WHEN p."status" = 'VALIDE' THEN "votes" END DESC,
    CASE WHEN p."status" = 'VALIDE' THEN p."reviewedAt" END DESC,
    p."createdAt", p."id""#;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Plan {
    pub id: String,
    #[sqlx(rename = "guildId")]
    pub guild_id: String,
    pub title: String,
    pub body: String,
    category: String,
    pub link: Option<String>,
    status: String,
    #[sqlx(rename = "authorId")]
    pub author: String,
    #[sqlx(rename = "createdAt")]
    pub created_at: DbTime,
    #[sqlx(rename = "reviewedById")]
    pub reviewed_by: Option<String>,
    #[sqlx(rename = "reviewedAt")]
    pub reviewed_at: Option<DbTime>,
    #[sqlx(rename = "reviewNote")]
    pub review_note: Option<String>,
    pub votes: i64,
}

impl Plan {
    /// Catégorie ; une catégorie retirée du code se range dans « Astuces diverses ».
    pub fn category(&self) -> Category {
        Category::from_code(&self.category).unwrap_or(Category::Astuce)
    }

    pub fn status(&self) -> Status {
        Status::from_code(&self.status).unwrap_or(Status::EnAttente)
    }

    #[cfg(test)]
    pub fn sample(id: &str, status: Status) -> Self {
        Self {
            id: id.to_owned(),
            guild_id: "g1".to_owned(),
            title: "Revente au port".to_owned(),
            body: "Le port rachète 20 % plus cher le soir.".to_owned(),
            category: Category::Argent.code().to_owned(),
            link: None,
            status: status.code().to_owned(),
            author: "u1".to_owned(),
            created_at: crate::util::time::utc(2026, 12, 5, 20, 0, 0),
            reviewed_by: None,
            reviewed_at: None,
            review_note: None,
            votes: 0,
        }
    }
}

/// Enregistre une proposition, en attente.
pub async fn create(db: &SqlitePool, guild: &str, draft: &Draft, author: &str, now: DbTime) -> Result<Plan> {
    let id = new_id();
    sqlx::query(
        r#"INSERT INTO "BonPlan" ("id", "guildId", "title", "body", "category", "link", "status", "authorId",
                                  "createdAt")
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
    )
    .bind(&id)
    .bind(guild)
    .bind(&draft.title)
    .bind(&draft.body)
    .bind(draft.category.code())
    .bind(&draft.link)
    .bind(Status::EnAttente.code())
    .bind(author)
    .bind(now)
    .execute(db)
    .await?;
    get(db, guild, &id).await?.ok_or_else(|| anyhow::anyhow!("bon plan {id} introuvable après création"))
}

pub async fn get(db: &SqlitePool, guild: &str, id: &str) -> Result<Option<Plan>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {COLUMNS} FROM "BonPlan" p WHERE p."guildId" = ? AND p."id" = ?"#
    )))
    .bind(guild)
    .bind(id)
    .fetch_optional(db)
    .await?)
}

/// Propositions en attente d'un membre.
pub async fn pending_count(db: &SqlitePool, guild: &str, author: &str) -> Result<i64> {
    Ok(sqlx::query_scalar(r#"SELECT COUNT(*) FROM "BonPlan" WHERE "guildId" = ? AND "authorId" = ? AND "status" = ?"#)
        .bind(guild)
        .bind(author)
        .bind(Status::EnAttente.code())
        .fetch_one(db)
        .await?)
}

/// Filtre d'une liste ; `None` : pas de filtre.
#[derive(Clone, Debug, Default)]
pub struct Filter<'a> {
    pub status: Option<Status>,
    pub category: Option<Category>,
    pub author: Option<&'a str>,
    pub limit: Option<i64>,
}

/// Bons plans d'un serveur, classés (voir `ORDER`).
pub async fn list(db: &SqlitePool, guild: &str, filter: &Filter<'_>) -> Result<Vec<Plan>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {COLUMNS} FROM "BonPlan" p
           WHERE p."guildId" = ?1 AND (?2 IS NULL OR p."status" = ?2) AND (?3 IS NULL OR p."category" = ?3)
             AND (?4 IS NULL OR p."authorId" = ?4)
           {ORDER} LIMIT ?5"#
    )))
    .bind(guild)
    .bind(filter.status.map(Status::code))
    .bind(filter.category.map(Category::code))
    .bind(filter.author)
    .bind(filter.limit.unwrap_or(-1))
    .fetch_all(db)
    .await?)
}

/// Décision du staff : passe de `from` à `to`. `false` si le statut a changé entre-temps.
pub async fn decide(
    db: &SqlitePool,
    guild: &str,
    id: &str,
    (from, to): (Status, Status),
    by: &str,
    note: Option<&str>,
    now: DbTime,
) -> Result<bool> {
    let done = sqlx::query(
        r#"UPDATE "BonPlan" SET "status" = ?, "reviewedById" = ?, "reviewedAt" = ?, "reviewNote" = ?
           WHERE "guildId" = ? AND "id" = ? AND "status" = ?"#,
    )
    .bind(to.code())
    .bind(by)
    .bind(now)
    .bind(note)
    .bind(guild)
    .bind(id)
    .bind(from.code())
    .execute(db)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Supprime une proposition encore en attente (retirée par son auteur).
pub async fn delete_pending(db: &SqlitePool, guild: &str, id: &str, author: &str) -> Result<bool> {
    let done =
        sqlx::query(r#"DELETE FROM "BonPlan" WHERE "guildId" = ? AND "id" = ? AND "authorId" = ? AND "status" = ?"#)
            .bind(guild)
            .bind(id)
            .bind(author)
            .bind(Status::EnAttente.code())
            .execute(db)
            .await?;
    Ok(done.rows_affected() > 0)
}

/// Vote ou retire son vote. `true` : la personne vote désormais pour ce bon plan.
pub async fn toggle_vote(db: &SqlitePool, guild: &str, id: &str, user: &str, now: DbTime) -> Result<bool> {
    let removed = sqlx::query(r#"DELETE FROM "BonPlanVote" WHERE "guildId" = ? AND "planId" = ? AND "userId" = ?"#)
        .bind(guild)
        .bind(id)
        .bind(user)
        .execute(db)
        .await?;
    if removed.rows_affected() > 0 {
        return Ok(false);
    }
    // Le bon plan doit être de ce serveur : l'identifiant vient du client.
    let added = sqlx::query(
        r#"INSERT INTO "BonPlanVote" ("planId", "guildId", "userId", "votedAt")
           SELECT "id", "guildId", ?, ? FROM "BonPlan" WHERE "guildId" = ? AND "id" = ?
           ON CONFLICT DO NOTHING"#,
    )
    .bind(user)
    .bind(now)
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?;
    Ok(added.rows_affected() > 0)
}

/// Bons plans pour lesquels `user` a voté.
pub async fn voted_by(db: &SqlitePool, guild: &str, user: &str) -> Result<HashSet<String>> {
    let rows: Vec<(String,)> =
        sqlx::query_as(r#"SELECT "planId" FROM "BonPlanVote" WHERE "guildId" = ? AND "userId" = ?"#)
            .bind(guild)
            .bind(user)
            .fetch_all(db)
            .await?;
    Ok(rows.into_iter().map(|(id,)| id).collect())
}

/// Nombre de propositions en attente (panneau, site).
pub async fn waiting(db: &SqlitePool, guild: &str) -> Result<i64> {
    Ok(sqlx::query_scalar(r#"SELECT COUNT(*) FROM "BonPlan" WHERE "guildId" = ? AND "status" = ?"#)
        .bind(guild)
        .bind(Status::EnAttente.code())
        .fetch_one(db)
        .await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::bonsplans::parse_draft;

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("bonsplans-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    fn at(hour: i8, minute: i8) -> DbTime {
        crate::util::time::utc(2026, 12, 5, hour, minute, 0)
    }

    fn draft(title: &str, category: &str) -> Draft {
        parse_draft(title, "Un texte assez long pour passer.", category, None).unwrap()
    }

    #[tokio::test]
    async fn a_proposal_waits_until_the_staff_decides() {
        let (db, dir) = temp_db().await;
        let plan = create(&db, "g1", &draft("Revente au port", "argent"), "u1", at(20, 0)).await.unwrap();
        assert_eq!((plan.status(), plan.category(), plan.votes), (Status::EnAttente, Category::Argent, 0));
        assert_eq!(pending_count(&db, "g1", "u1").await.unwrap(), 1);
        assert_eq!(waiting(&db, "g1").await.unwrap(), 1);
        let ok = decide(&db, "g1", &plan.id, (Status::EnAttente, Status::Valide), "u9", None, at(20, 5)).await;
        assert!(ok.unwrap());
        // Deux décisions croisées : la seconde ne trouve plus la proposition en attente.
        let late = decide(&db, "g1", &plan.id, (Status::EnAttente, Status::Refuse), "u8", Some("non"), at(20, 6));
        assert!(!late.await.unwrap());
        let validated = get(&db, "g1", &plan.id).await.unwrap().unwrap();
        assert_eq!((validated.status(), validated.reviewed_by.as_deref()), (Status::Valide, Some("u9")));
        assert_eq!(pending_count(&db, "g1", "u1").await.unwrap(), 0);
        // Un autre serveur ne voit ni ne décide rien.
        assert_eq!(get(&db, "g2", &plan.id).await.unwrap(), None);
        assert!(!decide(&db, "g2", &plan.id, (Status::Valide, Status::Retire), "x", None, at(21, 0)).await.unwrap());
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn only_the_author_deletes_a_waiting_proposal() {
        let (db, dir) = temp_db().await;
        let plan = create(&db, "g1", &draft("Revente au port", "argent"), "u1", at(20, 0)).await.unwrap();
        assert!(!delete_pending(&db, "g1", &plan.id, "u2").await.unwrap());
        assert!(!delete_pending(&db, "g2", &plan.id, "u1").await.unwrap());
        assert!(delete_pending(&db, "g1", &plan.id, "u1").await.unwrap());
        assert_eq!(get(&db, "g1", &plan.id).await.unwrap(), None);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn validated_tips_rank_by_votes_then_by_validation_date() {
        let (db, dir) = temp_db().await;
        let mut ids = Vec::new();
        for (minute, title, category) in [(0, "Ancien", "argent"), (1, "Récent", "argent"), (2, "Braquage", "braquage")]
        {
            let plan = create(&db, "g1", &draft(title, category), "u1", at(20, minute)).await.unwrap();
            decide(&db, "g1", &plan.id, (Status::EnAttente, Status::Valide), "u9", None, at(21, minute)).await.unwrap();
            ids.push(plan.id);
        }
        let waiting_plan = create(&db, "g1", &draft("En attente", "argent"), "u2", at(22, 0)).await.unwrap();
        assert!(toggle_vote(&db, "g1", &ids[0], "u2", at(23, 0)).await.unwrap());
        assert!(toggle_vote(&db, "g1", &ids[0], "u3", at(23, 0)).await.unwrap());
        assert!(toggle_vote(&db, "g1", &ids[2], "u2", at(23, 0)).await.unwrap());
        // Un vote venu d'un autre serveur ne compte pas.
        assert!(!toggle_vote(&db, "g2", &ids[1], "u2", at(23, 0)).await.unwrap());
        let titles = |plans: Vec<Plan>| plans.into_iter().map(|p| (p.title, p.votes)).collect::<Vec<_>>();
        let all = list(&db, "g1", &Filter::default()).await.unwrap();
        assert_eq!(
            titles(all),
            [("Ancien".into(), 2), ("Braquage".into(), 1), ("Récent".into(), 0), ("En attente".into(), 0)]
        );
        let argent = Filter { status: Some(Status::Valide), category: Some(Category::Argent), ..Filter::default() };
        assert_eq!(titles(list(&db, "g1", &argent).await.unwrap()), [("Ancien".into(), 2), ("Récent".into(), 0)]);
        let top = Filter { status: Some(Status::Valide), limit: Some(1), ..Filter::default() };
        assert_eq!(list(&db, "g1", &top).await.unwrap().len(), 1);
        let mine = Filter { author: Some("u2"), ..Filter::default() };
        assert_eq!(list(&db, "g1", &mine).await.unwrap()[0].id, waiting_plan.id);
        assert!(list(&db, "g2", &Filter::default()).await.unwrap().is_empty());

        // Voter deux fois retire le vote.
        assert!(!toggle_vote(&db, "g1", &ids[0], "u3", at(23, 5)).await.unwrap());
        assert_eq!(get(&db, "g1", &ids[0]).await.unwrap().unwrap().votes, 1);
        assert_eq!(voted_by(&db, "g1", "u2").await.unwrap(), HashSet::from([ids[0].clone(), ids[2].clone()]));
        assert!(voted_by(&db, "g2", "u2").await.unwrap().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }
}
