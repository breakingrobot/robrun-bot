//! Base des cibles de raid : fiches, captures, votes d'intérêt, clôture au
//! wipe. Toute requête est bornée au serveur (`"guildId"`).

use super::{Details, Status};
use crate::modules::raid::districts::{self, Named};
use crate::util::ids::new_id;
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

const COLUMNS: &str = r#"c."id", c."guildId", c."cycleId", c."name", c."district", c."colony", c."districtId",
    d."name" AS "districtName", d."tier" AS "districtTier", c."clan", c."notes", c."status", c."opId", c."threadId",
    c."createdById", c."createdAt", c."updatedById", c."updatedAt", c."closedAt""#;

/// District nommé d'une cible (absent sur une cible d'avant les districts nommés).
const DISTRICT_JOIN: &str = r#"LEFT JOIN "District" d ON d."id" = c."districtId" AND d."guildId" = c."guildId""#;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Cible {
    pub id: String,
    #[sqlx(rename = "guildId")]
    pub guild_id: String,
    #[sqlx(rename = "cycleId")]
    pub cycle_id: Option<String>,
    pub name: String,
    /// Numéro de district des cibles d'avant les districts nommés (0 ensuite).
    pub district: i64,
    pub colony: i64,
    #[sqlx(rename = "districtId")]
    pub district_id: Option<String>,
    #[sqlx(rename = "districtName")]
    pub district_name: Option<String>,
    #[sqlx(rename = "districtTier")]
    pub district_tier: Option<i64>,
    pub clan: Option<String>,
    pub notes: Option<String>,
    status: String,
    #[sqlx(rename = "opId")]
    pub op_id: Option<String>,
    #[sqlx(rename = "threadId")]
    pub thread_id: Option<String>,
    #[sqlx(rename = "createdById")]
    pub created_by: String,
    #[sqlx(rename = "createdAt")]
    pub created_at: DbTime,
    #[sqlx(rename = "updatedById")]
    pub updated_by: String,
    #[sqlx(rename = "updatedAt")]
    pub updated_at: DbTime,
    #[sqlx(rename = "closedAt")]
    pub closed_at: Option<DbTime>,
}

impl Cible {
    pub fn status(&self) -> Status {
        Status::from_code(&self.status).unwrap_or(Status::Reperee)
    }

    pub fn is_open(&self) -> bool {
        self.closed_at.is_none()
    }

    /// Cible du serveur `g1` fabriquée pour les tests de rendu ; close au wipe si `closed`.
    #[cfg(test)]
    pub fn sample(id: &str, name: &str, status: Status, closed: bool) -> Self {
        let at = crate::util::time::utc(2026, 12, 2, 10, 0, 0);
        Self {
            id: id.to_owned(),
            guild_id: "g1".to_owned(),
            cycle_id: Some("c1".to_owned()),
            name: name.to_owned(),
            district: 0,
            colony: 12,
            district_id: Some("d1".to_owned()),
            district_name: Some("Fall Rock".to_owned()),
            district_tier: Some(2),
            clan: None,
            notes: None,
            status: status.code().to_owned(),
            op_id: None,
            thread_id: None,
            created_by: "42".to_owned(),
            created_at: at,
            updated_by: "42".to_owned(),
            updated_at: at,
            closed_at: closed.then_some(at),
        }
    }

    /// District nommé, s'il y en a un.
    pub fn named_district(&self) -> Option<Named> {
        match (&self.district_id, &self.district_name, self.district_tier) {
            (Some(id), Some(name), Some(tier)) => Some(Named { id: id.clone(), name: name.clone(), tier }),
            _ => None,
        }
    }

    fn district_parts(&self) -> Option<(&str, i64)> {
        self.district_name.as_deref().zip(self.district_tier)
    }

    /// « Fall Rock T2 · colonie 12 » (« District 3 · colonie 12 » pour une ancienne cible).
    pub fn place(&self) -> String {
        districts::place(self.district_parts(), self.district, self.colony)
    }

    /// « Fall Rock T2 C12 », pour le titre du fil.
    pub fn short_place(&self) -> String {
        districts::short_place(self.district_parts(), self.district, self.colony)
    }
}

/// Cible à enregistrer, avec ses captures (type MIME, contenu) dans l'ordre.
pub struct NewCible<'a> {
    pub guild: &'a str,
    pub cycle_id: &'a str,
    pub details: &'a Details,
    /// District du référentiel du serveur.
    pub district: &'a Named,
    pub captures: &'a [(&'a str, Vec<u8>)],
    pub by: &'a str,
}

/// Capture d'une cible.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Capture {
    pub position: i64,
    #[sqlx(rename = "contentType")]
    pub content_type: String,
    pub data: Vec<u8>,
}

/// Enregistre une cible et ses captures en une transaction.
pub async fn create(db: &SqlitePool, new: NewCible<'_>, now: DbTime) -> Result<Cible> {
    let id = new_id();
    let details = new.details;
    let mut tx = db.begin().await?;
    sqlx::query(
        r#"INSERT INTO "Cible" ("id", "guildId", "cycleId", "name", "district", "colony", "districtId", "clan", "notes",
                                "createdById", "createdAt", "updatedById", "updatedAt")
           SELECT ?1, ?2, ?3, ?4, 0, ?5, d."id", ?7, ?8, ?9, ?10, ?9, ?10
           FROM "District" d WHERE d."id" = ?6 AND d."guildId" = ?2"#,
    )
    .bind(&id)
    .bind(new.guild)
    .bind(new.cycle_id)
    .bind(&details.name)
    .bind(details.colony)
    .bind(&new.district.id)
    .bind(&details.clan)
    .bind(&details.notes)
    .bind(new.by)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    for (position, (kind, data)) in (1_i64..).zip(new.captures) {
        sqlx::query(
            r#"INSERT INTO "CibleCapture" ("cibleId", "guildId", "position", "contentType", "data")
               VALUES (?, ?, ?, ?, ?)"#,
        )
        .bind(&id)
        .bind(new.guild)
        .bind(position)
        .bind(*kind)
        .bind(data)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    get(db, new.guild, &id).await?.ok_or_else(|| anyhow::anyhow!("cible {id} introuvable après création"))
}

/// Nombre de cibles repérées par `by` sur ce serveur depuis `since` (anti-abus).
pub async fn spotted_since(db: &SqlitePool, guild: &str, by: &str, since: DbTime) -> Result<i64> {
    let (count,): (i64,) =
        sqlx::query_as(r#"SELECT COUNT(*) FROM "Cible" WHERE "guildId" = ? AND "createdById" = ? AND "createdAt" > ?"#)
            .bind(guild)
            .bind(by)
            .bind(since)
            .fetch_one(db)
            .await?;
    Ok(count)
}

pub async fn get(db: &SqlitePool, guild: &str, id: &str) -> Result<Option<Cible>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {COLUMNS} FROM "Cible" c {DISTRICT_JOIN} WHERE c."guildId" = ? AND c."id" = ?"#
    )))
    .bind(guild)
    .bind(id)
    .fetch_optional(db)
    .await?)
}

/// Cible de la galerie, avec ses votes, le nombre de ses captures et son serveur de jeu.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Listed {
    #[sqlx(flatten)]
    pub cible: Cible,
    pub votes: i64,
    pub captures: i64,
    #[sqlx(rename = "serverId")]
    pub server_id: Option<String>,
}

/// Cibles avec leurs compteurs ; `filter` complète la clause `WHERE`.
fn listed_query(filter: &str) -> String {
    format!(
        r#"SELECT {COLUMNS},
               (SELECT COUNT(*) FROM "CibleVote" v WHERE v."cibleId" = c."id" AND v."guildId" = c."guildId") AS "votes",
               (SELECT COUNT(*) FROM "CibleCapture" k WHERE k."cibleId" = c."id" AND k."guildId" = c."guildId")
                   AS "captures",
               y."serverId" AS "serverId"
           FROM "Cible" c {DISTRICT_JOIN}
           LEFT JOIN "Cycle" y ON y."id" = c."cycleId" AND y."guildId" = c."guildId"
           WHERE c."guildId" = ? {filter}"#
    )
}

/// Cibles d'un serveur : ouvertes d'abord, puis par votes, la plus récente d'abord.
pub async fn list(db: &SqlitePool, guild: &str, limit: i64) -> Result<Vec<Listed>> {
    let filter = r#"ORDER BY c."closedAt" IS NOT NULL, "votes" DESC, c."createdAt" DESC, c."id" LIMIT ?"#;
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(listed_query(filter))).bind(guild).bind(limit).fetch_all(db).await?)
}

/// Une cible de la galerie.
pub async fn listed(db: &SqlitePool, guild: &str, id: &str) -> Result<Option<Listed>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(listed_query(r#"AND c."id" = ?"#)))
        .bind(guild)
        .bind(id)
        .fetch_optional(db)
        .await?)
}

pub async fn capture(db: &SqlitePool, guild: &str, id: &str, position: i64) -> Result<Option<Capture>> {
    Ok(sqlx::query_as(
        r#"SELECT "position", "contentType", "data" FROM "CibleCapture"
           WHERE "guildId" = ? AND "cibleId" = ? AND "position" = ?"#,
    )
    .bind(guild)
    .bind(id)
    .bind(position)
    .fetch_optional(db)
    .await?)
}

/// Corrige la saisie d'une cible ouverte ; `district` à `None` : inchangé.
/// `None` si elle n'existe pas ici ou est close.
pub async fn update_details(
    db: &SqlitePool,
    guild: &str,
    id: &str,
    (details, district): (&Details, Option<&Named>),
    by: &str,
    now: DbTime,
) -> Result<Option<Cible>> {
    // Un district nommé remplace l'ancien numéro (remis à 0), jamais un district d'un autre serveur.
    let done = sqlx::query(
        r#"UPDATE "Cible" SET "name" = ?1,
               "district" = CASE WHEN EXISTS (SELECT 1 FROM "District" d WHERE d."id" = ?2 AND d."guildId" = ?8)
                   THEN 0 ELSE "district" END,
               "districtId" = COALESCE((SELECT d."id" FROM "District" d WHERE d."id" = ?2 AND d."guildId" = ?8),
                                       "districtId"),
               "colony" = ?3, "clan" = ?4, "notes" = ?5, "updatedById" = ?6, "updatedAt" = ?7
           WHERE "guildId" = ?8 AND "id" = ?9 AND "closedAt" IS NULL"#,
    )
    .bind(&details.name)
    .bind(district.map(|d| d.id.as_str()))
    .bind(details.colony)
    .bind(&details.clan)
    .bind(&details.notes)
    .bind(by)
    .bind(now)
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Ok(None);
    }
    get(db, guild, id).await
}

/// Change le statut d'une cible ouverte. `None` si elle n'existe pas ici ou est close.
pub async fn set_status(
    db: &SqlitePool,
    guild: &str,
    id: &str,
    status: Status,
    by: &str,
    now: DbTime,
) -> Result<Option<Cible>> {
    let done = sqlx::query(
        r#"UPDATE "Cible" SET "status" = ?, "updatedById" = ?, "updatedAt" = ?
           WHERE "guildId" = ? AND "id" = ? AND "closedAt" IS NULL"#,
    )
    .bind(status.code())
    .bind(by)
    .bind(now)
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Ok(None);
    }
    get(db, guild, id).await
}

/// Résultat d'un vote d'intérêt (bascule).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voted {
    Added,
    Removed,
    Closed,
    NoCible,
}

/// Ajoute ou retire le vote d'intérêt de `user` sur une cible ouverte.
pub async fn vote(db: &SqlitePool, guild: &str, id: &str, user: &str, now: DbTime) -> Result<Voted> {
    let Some(cible) = get(db, guild, id).await? else { return Ok(Voted::NoCible) };
    if !cible.is_open() {
        return Ok(Voted::Closed);
    }
    let removed = sqlx::query(r#"DELETE FROM "CibleVote" WHERE "guildId" = ? AND "cibleId" = ? AND "userId" = ?"#)
        .bind(guild)
        .bind(id)
        .bind(user)
        .execute(db)
        .await?;
    if removed.rows_affected() > 0 {
        return Ok(Voted::Removed);
    }
    sqlx::query(
        r#"INSERT INTO "CibleVote" ("cibleId", "guildId", "userId", "votedAt") VALUES (?, ?, ?, ?)
           ON CONFLICT ("cibleId", "userId") DO NOTHING"#,
    )
    .bind(id)
    .bind(guild)
    .bind(user)
    .bind(now)
    .execute(db)
    .await?;
    Ok(Voted::Added)
}

/// Membres intéressés par une cible, dans l'ordre de leur vote.
pub async fn voters(db: &SqlitePool, guild: &str, id: &str) -> Result<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"SELECT "userId" FROM "CibleVote" WHERE "guildId" = ? AND "cibleId" = ? ORDER BY "votedAt", "userId""#,
    )
    .bind(guild)
    .bind(id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(user,)| user).collect())
}

/// Cibles pour lesquelles `user` a voté.
pub async fn my_votes(db: &SqlitePool, guild: &str, user: &str) -> Result<Vec<String>> {
    let rows: Vec<(String,)> =
        sqlx::query_as(r#"SELECT "cibleId" FROM "CibleVote" WHERE "guildId" = ? AND "userId" = ?"#)
            .bind(guild)
            .bind(user)
            .fetch_all(db)
            .await?;
    Ok(rows.into_iter().map(|(id,)| id).collect())
}

/// Issue d'une réservation de conversion en op.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claim {
    Claimed,
    NoCible,
    Closed,
    /// Une op ouverte est déjà née de la cible.
    OpOpen,
    /// Une autre conversion est en cours.
    Busy,
}

/// Une réservation abandonnée (redémarrage en pleine conversion) se reprend après ce délai.
const CLAIM_MINUTES: i64 = 10;

/// Réserve la conversion d'une cible ouverte en op, avant de créer l'op : mise à jour conditionnelle, si
/// bien que de deux conversions simultanées une seule passe. Refusée si une op ouverte en est déjà née.
pub async fn claim_op(db: &SqlitePool, guild: &str, id: &str, now: DbTime) -> Result<Claim> {
    let stale = DbTime(now.0 - jiff::SignedDuration::from_mins(CLAIM_MINUTES));
    let done = sqlx::query(
        r#"UPDATE "Cible" AS c SET "opClaimedAt" = ?
           WHERE c."guildId" = ? AND c."id" = ? AND c."closedAt" IS NULL
             AND (c."opClaimedAt" IS NULL OR c."opClaimedAt" <= ?)
             AND NOT EXISTS (
                 SELECT 1 FROM "Op" o WHERE o."id" = c."opId" AND o."guildId" = c."guildId" AND o."closedAt" IS NULL
             )"#,
    )
    .bind(now)
    .bind(guild)
    .bind(id)
    .bind(stale)
    .execute(db)
    .await?;
    if done.rows_affected() == 1 {
        return Ok(Claim::Claimed);
    }
    let Some(cible) = get(db, guild, id).await? else { return Ok(Claim::NoCible) };
    if !cible.is_open() {
        return Ok(Claim::Closed);
    }
    let op_open = match &cible.op_id {
        Some(op_id) => crate::modules::ops::service::get(db, guild, op_id).await?.is_some_and(|op| op.is_open()),
        None => false,
    };
    Ok(if op_open { Claim::OpOpen } else { Claim::Busy })
}

/// Rend la réservation d'une conversion qui n'a pas abouti.
pub async fn release_op(db: &SqlitePool, guild: &str, id: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "Cible" SET "opClaimedAt" = NULL WHERE "guildId" = ? AND "id" = ?"#)
        .bind(guild)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Rattache l'op créée à partir d'une cible ouverte, qui passe « planifiée », et rend la réservation.
pub async fn link_op(
    db: &SqlitePool,
    guild: &str,
    id: &str,
    op_id: &str,
    by: &str,
    now: DbTime,
) -> Result<Option<Cible>> {
    let done = sqlx::query(
        r#"UPDATE "Cible" SET "opId" = ?, "status" = ?, "updatedById" = ?, "updatedAt" = ?, "opClaimedAt" = NULL
           WHERE "guildId" = ? AND "id" = ? AND "closedAt" IS NULL"#,
    )
    .bind(op_id)
    .bind(Status::Planifiee.code())
    .bind(by)
    .bind(now)
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Ok(None);
    }
    get(db, guild, id).await
}

/// Note le fil de la fiche dans le forum.
pub async fn set_thread(db: &SqlitePool, guild: &str, id: &str, thread: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "Cible" SET "threadId" = ? WHERE "guildId" = ? AND "id" = ?"#)
        .bind(thread)
        .bind(guild)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Clôt, tous serveurs, les cibles ouvertes dont le cycle est clos (wipe) ou a
/// disparu ; renvoie celles qui viennent d'être closes (fiches à verrouiller).
pub async fn close_wiped(db: &SqlitePool, now: DbTime) -> Result<Vec<Cible>> {
    let closed: Vec<(String, String)> = sqlx::query_as(
        r#"UPDATE "Cible" AS c SET "closedAt" = ?
           WHERE c."closedAt" IS NULL AND NOT EXISTS (
               SELECT 1 FROM "Cycle" y WHERE y."id" = c."cycleId" AND y."guildId" = c."guildId" AND y."closedAt" IS NULL
           )
           RETURNING "guildId", "id""#,
    )
    .bind(now)
    .fetch_all(db)
    .await?;
    let mut cibles = Vec::with_capacity(closed.len());
    for (guild, id) in closed {
        cibles.extend(get(db, &guild, &id).await?);
    }
    Ok(cibles)
}

/// Cibles ouvertes d'un district (fiches à remettre à jour après une correction du district).
pub async fn open_in_district(db: &SqlitePool, guild: &str, district_id: &str) -> Result<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"SELECT "id" FROM "Cible" WHERE "guildId" = ? AND "districtId" = ? AND "closedAt" IS NULL
           ORDER BY "createdAt", "id""#,
    )
    .bind(guild)
    .bind(district_id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(id,)| id).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::cibles::Details;
    use crate::modules::cycle::service::{self as cycles, NewCycle, Opened, WipeSource};

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("cibles-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    fn at(day: i8, hour: i8, minute: i8) -> DbTime {
        crate::util::time::utc(2026, 12, day, hour, minute, 0)
    }

    /// Cycle en cours de `guild` sur le serveur de jeu donné.
    async fn cycle(db: &SqlitePool, guild: &str, server: &str) -> String {
        let new = NewCycle {
            guild,
            server_id: server,
            server_name: None,
            opened_at: at(1, 17, 0),
            wipe_at: at(8, 17, 0),
            source: WipeSource::Computed,
            by: "lead",
        };
        match cycles::open(db, new, at(1, 18, 0)).await.unwrap() {
            Opened::New(cycle) | Opened::Already(cycle) => cycle.id,
        }
    }

    fn details(name: &str) -> Details {
        Details { name: name.to_owned(), district: None, colony: 12, clan: Some("[KRA]".to_owned()), notes: None }
    }

    async fn district(db: &SqlitePool, guild: &str, name: &str, tier: i64) -> Named {
        let input = districts::Input { name: name.to_owned(), tier: Some(tier) };
        districts::service::resolve(db, guild, &input, "u1", at(1, 20, 0)).await.unwrap().unwrap()
    }

    /// Cible repérée dans Fall Rock T2, colonie 12.
    async fn spot(db: &SqlitePool, guild: &str, cycle: &str, name: &str, by: &str, when: DbTime) -> Cible {
        let captures = [("image/png", vec![1, 2, 3]), ("image/webp", vec![4, 5])];
        let rock = district(db, guild, "Fall Rock", 2).await;
        let new =
            NewCible { guild, cycle_id: cycle, details: &details(name), district: &rock, captures: &captures, by };
        create(db, new, when).await.unwrap()
    }

    #[tokio::test]
    async fn a_target_is_saved_with_its_captures_and_stays_on_its_server() {
        let (db, dir) = temp_db().await;
        let cycle = cycle(&db, "g1", "EU-0 1810").await;
        let target = spot(&db, "g1", &cycle, "Entrepôt", "u1", at(2, 10, 0)).await;
        assert_eq!((target.status(), target.created_by.as_str(), target.is_open()), (Status::Reperee, "u1", true));
        assert_eq!(
            (target.name.as_str(), target.place(), target.clan.as_deref()),
            ("Entrepôt", "Fall Rock T2 · colonie 12".to_owned(), Some("[KRA]"))
        );
        assert_eq!(target.short_place(), "Fall Rock T2 C12");
        assert_eq!(get(&db, "g1", &target.id).await.unwrap(), Some(target.clone()));
        assert_eq!(get(&db, "g2", &target.id).await.unwrap(), None);
        let first = capture(&db, "g1", &target.id, 1).await.unwrap().unwrap();
        assert_eq!((first.content_type.as_str(), first.data), ("image/png", vec![1, 2, 3]));
        let second = capture(&db, "g1", &target.id, 2).await.unwrap().unwrap();
        assert_eq!((second.content_type.as_str(), second.data), ("image/webp", vec![4, 5]));
        assert_eq!(capture(&db, "g2", &target.id, 2).await.unwrap(), None);
        assert!(list(&db, "g2", 50).await.unwrap().is_empty());
        let shown = listed(&db, "g1", &target.id).await.unwrap().unwrap();
        assert_eq!((shown.server_id.as_deref(), shown.captures, shown.votes), (Some("EU-0 1810"), 2, 0));
        assert_eq!(listed(&db, "g2", &target.id).await.unwrap(), None);
        // Anti-abus : compte par personne, par serveur, depuis un instant donné.
        assert_eq!(spotted_since(&db, "g1", "u1", at(2, 9, 30)).await.unwrap(), 1);
        assert_eq!(spotted_since(&db, "g1", "u1", at(2, 10, 0)).await.unwrap(), 0);
        assert_eq!(spotted_since(&db, "g1", "u2", at(2, 9, 30)).await.unwrap(), 0);
        assert_eq!(spotted_since(&db, "g2", "u1", at(2, 9, 30)).await.unwrap(), 0);
        std::fs::remove_dir_all(dir).ok();
    }
    #[tokio::test]
    async fn a_target_is_corrected_and_its_status_follows_until_the_wipe_closes_it() {
        let (db, dir) = temp_db().await;
        let eu = cycle(&db, "g1", "EU-0 1810").await;
        let us = cycle(&db, "g1", "US-0 2020").await;
        let target = spot(&db, "g1", &eu, "Entrepôt", "u1", at(2, 10, 0)).await;
        let other = spot(&db, "g1", &us, "Ferme", "u1", at(2, 11, 0)).await;
        // Deux cibles peuvent partager une colonie (même district, même colonie).
        assert_eq!(other.place(), target.place());
        let gate = district(&db, "g1", "Iron Gate", 1).await;
        let fixed = Details { notes: Some("Tourelles au nord".to_owned()), colony: 3, ..details("Entrepôt rouge") };
        let saved =
            update_details(&db, "g1", &target.id, (&fixed, Some(&gate)), "u2", at(2, 12, 0)).await.unwrap().unwrap();
        assert_eq!(
            (saved.name.as_str(), saved.place(), saved.updated_by.as_str()),
            ("Entrepôt rouge", "Iron Gate T1 · colonie 3".to_owned(), "u2")
        );
        assert_eq!(saved.notes.as_deref(), Some("Tourelles au nord"));
        // Sans district : il reste ; un district d'un autre serveur n'est jamais pris.
        let kept = update_details(&db, "g1", &target.id, (&fixed, None), "u2", at(2, 12, 0)).await.unwrap().unwrap();
        assert_eq!(kept.named_district(), Some(gate.clone()));
        let foreign = district(&db, "g2", "Dust Bowl", 3).await;
        let guarded =
            update_details(&db, "g1", &target.id, (&fixed, Some(&foreign)), "u2", at(2, 12, 0)).await.unwrap().unwrap();
        assert_eq!(guarded.named_district(), Some(gate.clone()));
        assert_eq!(update_details(&db, "g2", &target.id, (&fixed, None), "x", at(2, 12, 0)).await.unwrap(), None);
        assert_eq!(open_in_district(&db, "g1", &gate.id).await.unwrap(), std::slice::from_ref(&target.id));
        let raided = set_status(&db, "g1", &target.id, Status::Raidee, "u3", at(2, 13, 0)).await.unwrap().unwrap();
        assert_eq!((raided.status(), raided.updated_by.as_str()), (Status::Raidee, "u3"));
        assert_eq!(set_status(&db, "g2", &target.id, Status::Vide, "x", at(2, 13, 0)).await.unwrap(), None);
        set_thread(&db, "g1", &target.id, "5000").await.unwrap();
        set_thread(&db, "g2", &target.id, "6000").await.unwrap();
        assert_eq!(get(&db, "g1", &target.id).await.unwrap().unwrap().thread_id.as_deref(), Some("5000"));

        // Wipe du serveur EU : ses cibles sont closes une fois, celles du serveur US restent ouvertes.
        cycles::close(&db, "g1", &eu, at(8, 17, 0)).await.unwrap();
        let closed = close_wiped(&db, at(8, 17, 1)).await.unwrap();
        assert_eq!(closed.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), [target.id.as_str()]);
        assert_eq!(closed[0].closed_at, Some(at(8, 17, 1)));
        assert!(close_wiped(&db, at(8, 17, 2)).await.unwrap().is_empty());
        assert!(get(&db, "g1", &other.id).await.unwrap().unwrap().is_open());
        // Close : plus de correction ni de statut, la fiche reste lisible.
        assert_eq!(update_details(&db, "g1", &target.id, (&fixed, None), "u2", at(8, 18, 0)).await.unwrap(), None);
        assert_eq!(closed[0].place(), "Iron Gate T1 · colonie 3", "une cible close garde son emplacement");
        assert!(open_in_district(&db, "g1", &gate.id).await.unwrap().is_empty());
        assert_eq!(set_status(&db, "g1", &target.id, Status::Vide, "u2", at(8, 18, 0)).await.unwrap(), None);
        let listed: Vec<(String, bool)> =
            list(&db, "g1", 50).await.unwrap().into_iter().map(|l| (l.cible.name.clone(), l.cible.is_open())).collect();
        assert_eq!(listed, [("Ferme".to_owned(), true), ("Entrepôt rouge".to_owned(), false)]);
        std::fs::remove_dir_all(dir).ok();
    }
    #[tokio::test]
    async fn members_vote_their_interest_once_and_an_op_plans_the_target() {
        let (db, dir) = temp_db().await;
        let eu = cycle(&db, "g1", "EU-0 1810").await;
        let target = spot(&db, "g1", &eu, "Entrepôt", "u1", at(2, 10, 0)).await;
        let quiet = spot(&db, "g1", &eu, "Ferme", "u1", at(2, 11, 0)).await;
        assert_eq!(vote(&db, "g1", &target.id, "u2", at(2, 12, 0)).await.unwrap(), Voted::Added);
        assert_eq!(vote(&db, "g1", &target.id, "u3", at(2, 12, 1)).await.unwrap(), Voted::Added);
        assert_eq!(vote(&db, "g1", &target.id, "u3", at(2, 12, 2)).await.unwrap(), Voted::Removed);
        assert_eq!(vote(&db, "g1", &target.id, "u4", at(2, 12, 3)).await.unwrap(), Voted::Added);
        assert_eq!(vote(&db, "g2", &target.id, "u5", at(2, 12, 3)).await.unwrap(), Voted::NoCible);
        assert_eq!(voters(&db, "g1", &target.id).await.unwrap(), ["u2", "u4"]);
        // La plus soutenue passe devant, même plus ancienne.
        let order: Vec<(String, i64)> =
            list(&db, "g1", 50).await.unwrap().into_iter().map(|l| (l.cible.name.clone(), l.votes)).collect();
        assert_eq!(order, [("Entrepôt".to_owned(), 2), ("Ferme".to_owned(), 0)]);

        let op = crate::modules::ops::service::create(
            &db,
            crate::modules::ops::service::NewOp {
                guild: "g1",
                cycle_id: Some(&eu),
                kind: crate::modules::ops::Kind::Raid,
                title: "Raid · Entrepôt",
                size: None,
                starts_at: at(3, 21, 0),
                by: "lead",
            },
            at(2, 13, 0),
        )
        .await
        .unwrap();
        assert_eq!(link_op(&db, "g2", &target.id, &op.id, "x", at(2, 13, 0)).await.unwrap(), None);
        let planned = link_op(&db, "g1", &target.id, &op.id, "lead", at(2, 13, 0)).await.unwrap().unwrap();
        assert_eq!((planned.status(), planned.op_id.as_deref()), (Status::Planifiee, Some(op.id.as_str())));

        // Close au wipe : plus de vote.
        cycles::close(&db, "g1", &eu, at(8, 17, 0)).await.unwrap();
        close_wiped(&db, at(8, 17, 1)).await.unwrap();
        assert_eq!(vote(&db, "g1", &quiet.id, "u2", at(8, 18, 0)).await.unwrap(), Voted::Closed);
        std::fs::remove_dir_all(dir).ok();
    }
    #[tokio::test]
    async fn two_simultaneous_conversions_create_a_single_op() {
        let (db, dir) = temp_db().await;
        let eu = cycle(&db, "g1", "EU-0 1810").await;
        let target = spot(&db, "g1", &eu, "Entrepôt", "u1", at(2, 10, 0)).await;
        assert_eq!(claim_op(&db, "g2", &target.id, at(2, 13, 0)).await.unwrap(), Claim::NoCible);
        // Le premier réserve la conversion ; le second, arrivé avant la création de l'op, est refusé.
        assert_eq!(claim_op(&db, "g1", &target.id, at(2, 13, 0)).await.unwrap(), Claim::Claimed);
        assert_eq!(claim_op(&db, "g1", &target.id, at(2, 13, 0)).await.unwrap(), Claim::Busy);
        // Création de l'op refusée (heure passée…) : la réservation est rendue.
        release_op(&db, "g1", &target.id).await.unwrap();
        assert_eq!(claim_op(&db, "g1", &target.id, at(2, 13, 1)).await.unwrap(), Claim::Claimed);

        let op = crate::modules::ops::service::create(
            &db,
            crate::modules::ops::service::NewOp {
                guild: "g1",
                cycle_id: Some(&eu),
                kind: crate::modules::ops::Kind::Raid,
                title: "Raid · Entrepôt",
                size: None,
                starts_at: at(3, 21, 0),
                by: "lead",
            },
            at(2, 13, 1),
        )
        .await
        .unwrap();
        link_op(&db, "g1", &target.id, &op.id, "lead", at(2, 13, 2)).await.unwrap().unwrap();
        // Op ouverte : pas de seconde conversion, même longtemps après.
        assert_eq!(claim_op(&db, "g1", &target.id, at(4, 13, 0)).await.unwrap(), Claim::OpOpen);
        crate::modules::ops::service::close(
            &db,
            "g1",
            &op.id,
            crate::modules::ops::Outcome::Annulee,
            None,
            "lead",
            at(3, 22, 0),
        )
        .await
        .unwrap();
        assert_eq!(claim_op(&db, "g1", &target.id, at(4, 13, 0)).await.unwrap(), Claim::Claimed);
        // Réservation abandonnée (redémarrage en pleine conversion) : reprise au bout de dix minutes.
        assert_eq!(claim_op(&db, "g1", &target.id, at(4, 13, 9)).await.unwrap(), Claim::Busy);
        assert_eq!(claim_op(&db, "g1", &target.id, at(4, 13, 11)).await.unwrap(), Claim::Claimed);

        cycles::close(&db, "g1", &eu, at(8, 17, 0)).await.unwrap();
        close_wiped(&db, at(8, 17, 1)).await.unwrap();
        assert_eq!(claim_op(&db, "g1", &target.id, at(8, 18, 0)).await.unwrap(), Claim::Closed);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_target_spotted_before_named_districts_stays_readable() {
        let (db, dir) = temp_db().await;
        let eu = cycle(&db, "g1", "EU-0 1810").await;
        let target = spot(&db, "g1", &eu, "Entrepôt", "u1", at(2, 10, 0)).await;
        sqlx::query(r#"UPDATE "Cible" SET "district" = 3, "plot" = '7B', "districtId" = NULL WHERE "id" = ?"#)
            .bind(&target.id)
            .execute(&db)
            .await
            .unwrap();
        let old = get(&db, "g1", &target.id).await.unwrap().unwrap();
        assert_eq!(
            (old.place(), old.short_place(), old.named_district()),
            ("District 3 · colonie 12".to_owned(), "D3 C12".to_owned(), None)
        );
        // Une correction sans district garde l'ancien numéro ; avec un district nommé, il le remplace.
        let kept = update_details(&db, "g1", &target.id, (&details("Entrepôt"), None), "u1", at(2, 11, 0))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(kept.place(), "District 3 · colonie 12");
        let rock = district(&db, "g1", "Fall Rock", 2).await;
        let named = update_details(&db, "g1", &target.id, (&details("Entrepôt"), Some(&rock)), "u1", at(2, 12, 0))
            .await
            .unwrap()
            .unwrap();
        assert_eq!((named.place(), named.district), ("Fall Rock T2 · colonie 12".to_owned(), 0));
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_member_who_leaves_takes_their_votes_away_not_the_targets() {
        let (db, dir) = temp_db().await;
        let eu = cycle(&db, "g1", "EU-0 1810").await;
        let target = spot(&db, "g1", &eu, "Entrepôt", "u1", at(2, 10, 0)).await;
        vote(&db, "g1", &target.id, "u1", at(2, 12, 0)).await.unwrap();
        vote(&db, "g1", &target.id, "u2", at(2, 12, 0)).await.unwrap();
        assert!(crate::modules::depart::traced_users(&db, "g1").await.unwrap().contains(&"u2".to_owned()));
        crate::modules::depart::erase(&db, "g1", "u1").await.unwrap();
        assert_eq!(voters(&db, "g1", &target.id).await.unwrap(), ["u2"]);
        assert!(get(&db, "g1", &target.id).await.unwrap().is_some(), "la fiche reste au clan");
        std::fs::remove_dir_all(dir).ok();
    }
}
