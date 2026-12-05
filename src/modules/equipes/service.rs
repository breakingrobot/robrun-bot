//! Équipes en base : création, inscriptions, capitaine, réserve.

use crate::util::ids::new_id;
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::{Sqlite, SqlitePool, Transaction};
use std::collections::HashMap;

/// Titulaires d'une équipe : la taille d'un groupe en jeu.
pub const TITULAIRES_MAX: i64 = 3;
/// Longueur maximale d'un nom d'équipe.
pub const NAME_MAX: usize = 32;

/// Place d'un membre dans une équipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, sqlx::Type)]
#[sqlx(rename_all = "UPPERCASE")]
pub enum Role {
    Titulaire,
    Remplacant,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Member {
    #[sqlx(rename = "userId")]
    pub user_id: String,
    pub role: Role,
}

/// Équipe d'un cycle, avec ses membres : titulaires d'abord, par ancienneté.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Team {
    pub id: String,
    #[sqlx(rename = "cycleId")]
    pub cycle_id: String,
    pub name: String,
    pub color: Option<u32>,
    #[sqlx(rename = "captainId")]
    pub captain_id: String,
    #[sqlx(rename = "voiceChannelId")]
    pub voice_channel_id: Option<String>,
    #[sqlx(rename = "threadId")]
    pub thread_id: Option<String>,
    #[sqlx(skip)]
    pub members: Vec<Member>,
}

/// Équipe à fonder.
pub struct NewTeam<'a> {
    pub guild: &'a str,
    pub cycle_id: &'a str,
    pub name: &'a str,
    pub color: Option<u32>,
    /// Le fondateur : premier titulaire et capitaine.
    pub captain: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Created {
    Team(Team),
    /// Nom vide ou trop long.
    BadName,
    /// Une équipe de ce cycle porte déjà ce nom.
    NameTaken,
    /// Le fondateur est déjà titulaire d'une équipe de ce cycle.
    AlreadyTitulaire,
    /// Pas de cycle en cours avec cet identifiant sur ce serveur Discord.
    NoCycle,
}

const COLUMNS: &str = r#""id", "cycleId", "name", "color", "captainId", "voiceChannelId", "threadId""#;

async fn is_titulaire(tx: &mut Transaction<'_, Sqlite>, cycle_id: &str, user: &str) -> Result<bool> {
    let found: Option<(i64,)> =
        sqlx::query_as(r#"SELECT 1 FROM "TeamMember" WHERE "cycleId" = ? AND "userId" = ? AND "role" = 'TITULAIRE'"#)
            .bind(cycle_id)
            .bind(user)
            .fetch_optional(&mut **tx)
            .await?;
    Ok(found.is_some())
}

async fn add_member(
    tx: &mut Transaction<'_, Sqlite>,
    team_id: &str,
    cycle_id: &str,
    user: &str,
    role: Role,
    now: DbTime,
) -> Result<()> {
    sqlx::query(
        r#"INSERT INTO "TeamMember" ("teamId", "userId", "cycleId", "role", "joinedAt") VALUES (?, ?, ?, ?, ?)
           ON CONFLICT ("teamId", "userId") DO UPDATE SET "role" = excluded."role""#,
    )
    .bind(team_id)
    .bind(user)
    .bind(cycle_id)
    .bind(role)
    .bind(now)
    .execute(&mut **tx)
    .await?;
    // Une place de titulaire sort de la réserve ; un remplaçant y reste disponible.
    if role != Role::Titulaire {
        return Ok(());
    }
    sqlx::query(r#"DELETE FROM "TeamReserve" WHERE "cycleId" = ? AND "userId" = ?"#)
        .bind(cycle_id)
        .bind(user)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Fonde une équipe dans un cycle en cours ; le fondateur en est titulaire et capitaine.
pub async fn create(db: &SqlitePool, new: NewTeam<'_>, now: DbTime) -> Result<Created> {
    let name = new.name.trim();
    if name.is_empty() || name.chars().count() > NAME_MAX {
        return Ok(Created::BadName);
    }
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let cycle: Option<(i64,)> =
        sqlx::query_as(r#"SELECT 1 FROM "Cycle" WHERE "guildId" = ? AND "id" = ? AND "closedAt" IS NULL"#)
            .bind(new.guild)
            .bind(new.cycle_id)
            .fetch_optional(&mut *tx)
            .await?;
    if cycle.is_none() {
        return Ok(Created::NoCycle);
    }
    let taken: Option<(i64,)> =
        sqlx::query_as(r#"SELECT 1 FROM "Team" WHERE "cycleId" = ? AND "name" = ? COLLATE NOCASE"#)
            .bind(new.cycle_id)
            .bind(name)
            .fetch_optional(&mut *tx)
            .await?;
    if taken.is_some() {
        return Ok(Created::NameTaken);
    }
    if is_titulaire(&mut tx, new.cycle_id, new.captain).await? {
        return Ok(Created::AlreadyTitulaire);
    }
    let id = new_id();
    sqlx::query(
        r#"INSERT INTO "Team" ("id", "guildId", "cycleId", "name", "color", "captainId", "createdAt")
           VALUES (?, ?, ?, ?, ?, ?, ?)"#,
    )
    .bind(&id)
    .bind(new.guild)
    .bind(new.cycle_id)
    .bind(name)
    .bind(new.color)
    .bind(new.captain)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    add_member(&mut tx, &id, new.cycle_id, new.captain, Role::Titulaire, now).await?;
    tx.commit().await?;
    Ok(Created::Team(Team {
        id,
        cycle_id: new.cycle_id.to_owned(),
        name: name.to_owned(),
        color: new.color,
        captain_id: new.captain.to_owned(),
        voice_channel_id: None,
        thread_id: None,
        members: vec![Member { user_id: new.captain.to_owned(), role: Role::Titulaire }],
    }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joined {
    /// Inscrit à la place demandée.
    Added,
    /// Les trois places de titulaire sont prises.
    Full,
    /// Le membre est déjà titulaire d'une autre équipe de ce cycle.
    AlreadyTitulaire,
    /// Pas d'équipe avec cet identifiant dans un cycle en cours de ce serveur Discord.
    NoTeam,
}

/// Cycle d'une équipe, si elle appartient à un cycle en cours du serveur Discord.
async fn open_team_cycle(tx: &mut Transaction<'_, Sqlite>, guild: &str, team_id: &str) -> Result<Option<String>> {
    let found: Option<(String,)> = sqlx::query_as(
        r#"SELECT t."cycleId" FROM "Team" t JOIN "Cycle" c ON c."id" = t."cycleId" AND c."guildId" = t."guildId"
           WHERE t."guildId" = ? AND t."id" = ? AND c."closedAt" IS NULL"#,
    )
    .bind(guild)
    .bind(team_id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(found.map(|(cycle_id,)| cycle_id))
}

/// Inscrit un membre dans une équipe, ou change sa place s'il y est déjà.
pub async fn join(db: &SqlitePool, guild: &str, team_id: &str, user: &str, role: Role, now: DbTime) -> Result<Joined> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let Some(cycle_id) = open_team_cycle(&mut tx, guild, team_id).await? else {
        return Ok(Joined::NoTeam);
    };
    let current: Option<(Role,)> =
        sqlx::query_as(r#"SELECT "role" FROM "TeamMember" WHERE "teamId" = ? AND "userId" = ?"#)
            .bind(team_id)
            .bind(user)
            .fetch_optional(&mut *tx)
            .await?;
    if current == Some((role,)) {
        return Ok(Joined::Added);
    }
    if role == Role::Titulaire {
        if is_titulaire(&mut tx, &cycle_id, user).await? {
            return Ok(Joined::AlreadyTitulaire);
        }
        let (titulaires,): (i64,) =
            sqlx::query_as(r#"SELECT COUNT(*) FROM "TeamMember" WHERE "teamId" = ? AND "role" = 'TITULAIRE'"#)
                .bind(team_id)
                .fetch_one(&mut *tx)
                .await?;
        if titulaires >= TITULAIRES_MAX {
            return Ok(Joined::Full);
        }
    }
    add_member(&mut tx, team_id, &cycle_id, user, role, now).await?;
    tx.commit().await?;
    Ok(Joined::Added)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Left {
    /// Retiré ; l'équipe garde son capitaine.
    Removed,
    /// Le capitaine est parti : ce membre prend sa suite.
    CaptainNow(String),
    /// Le dernier membre est parti : l'équipe est supprimée.
    Disbanded(Team),
    NotMember,
}

/// Ordre de succession : titulaires d'abord, par ancienneté.
const SENIORITY: &str = r#""role" = 'TITULAIRE' DESC, "joinedAt", "userId""#;

/// Retire un membre de son équipe. Le capitaine qui part laisse sa place au
/// plus ancien titulaire, à défaut au plus ancien remplaçant.
pub async fn leave(db: &SqlitePool, guild: &str, team_id: &str, user: &str) -> Result<Left> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let outcome = leave_in(&mut tx, guild, team_id, user).await?;
    tx.commit().await?;
    Ok(outcome)
}

/// `leave` dans une transaction ouverte par l'appelant (départ du serveur :
/// toutes les données du membre partent ensemble).
pub async fn leave_in(tx: &mut Transaction<'_, Sqlite>, guild: &str, team_id: &str, user: &str) -> Result<Left> {
    let Some(_) = open_team_cycle(tx, guild, team_id).await? else {
        return Ok(Left::NotMember);
    };
    let removed = sqlx::query(r#"DELETE FROM "TeamMember" WHERE "teamId" = ? AND "userId" = ?"#)
        .bind(team_id)
        .bind(user)
        .execute(&mut **tx)
        .await?
        .rows_affected();
    if removed == 0 {
        return Ok(Left::NotMember);
    }
    let heir: Option<(String,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT "userId" FROM "TeamMember" WHERE "teamId" = ? ORDER BY {SENIORITY} LIMIT 1"#
    )))
    .bind(team_id)
    .fetch_optional(&mut **tx)
    .await?;
    let outcome = match heir {
        None => {
            // L'équipe supprimée est rendue : ses salons Discord restent à retirer.
            let gone: Team = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                r#"DELETE FROM "Team" WHERE "guildId" = ? AND "id" = ? RETURNING {COLUMNS}"#
            )))
            .bind(guild)
            .bind(team_id)
            .fetch_one(&mut **tx)
            .await?;
            Left::Disbanded(gone)
        }
        Some((heir,)) => {
            let handed = sqlx::query(
                r#"UPDATE "Team" SET "captainId" = ? WHERE "guildId" = ? AND "id" = ? AND "captainId" = ?"#,
            )
            .bind(&heir)
            .bind(guild)
            .bind(team_id)
            .bind(user)
            .execute(&mut **tx)
            .await?
            .rows_affected();
            if handed > 0 { Left::CaptainNow(heir) } else { Left::Removed }
        }
    };
    Ok(outcome)
}

/// Nomme capitaine un membre de l'équipe ; `false` s'il n'en fait pas partie,
/// ou si le cycle de l'équipe est clos.
pub async fn set_captain(db: &SqlitePool, guild: &str, team_id: &str, user: &str) -> Result<bool> {
    let named = sqlx::query(
        r#"UPDATE "Team" SET "captainId" = ?1 WHERE "guildId" = ?2 AND "id" = ?3
           AND EXISTS (SELECT 1 FROM "TeamMember" WHERE "teamId" = ?3 AND "userId" = ?1)
           AND EXISTS (SELECT 1 FROM "Cycle" c
                       WHERE c."guildId" = ?2 AND c."id" = "Team"."cycleId" AND c."closedAt" IS NULL)"#,
    )
    .bind(user)
    .bind(guild)
    .bind(team_id)
    .execute(db)
    .await?
    .rows_affected();
    Ok(named > 0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edited {
    Done,
    BadName,
    NameTaken,
    NoTeam,
}

/// Change le nom et la couleur d'une équipe.
pub async fn edit(db: &SqlitePool, guild: &str, team_id: &str, name: &str, color: Option<u32>) -> Result<Edited> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > NAME_MAX {
        return Ok(Edited::BadName);
    }
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let Some(cycle_id) = open_team_cycle(&mut tx, guild, team_id).await? else {
        return Ok(Edited::NoTeam);
    };
    let taken: Option<(i64,)> =
        sqlx::query_as(r#"SELECT 1 FROM "Team" WHERE "cycleId" = ? AND "name" = ? COLLATE NOCASE AND "id" <> ?"#)
            .bind(&cycle_id)
            .bind(name)
            .bind(team_id)
            .fetch_optional(&mut *tx)
            .await?;
    if taken.is_some() {
        return Ok(Edited::NameTaken);
    }
    sqlx::query(r#"UPDATE "Team" SET "name" = ?, "color" = ? WHERE "guildId" = ? AND "id" = ?"#)
        .bind(name)
        .bind(color)
        .bind(guild)
        .bind(team_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Edited::Done)
}

/// Supprime une équipe et ses inscriptions, même d'un cycle clos, et la rend
/// (sans ses membres) : ses salons Discord restent à retirer.
pub async fn delete(db: &SqlitePool, guild: &str, team_id: &str) -> Result<Option<Team>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"DELETE FROM "Team" WHERE "guildId" = ? AND "id" = ? RETURNING {COLUMNS}"#
    )))
    .bind(guild)
    .bind(team_id)
    .fetch_optional(db)
    .await?)
}

/// Une équipe et ses membres.
pub async fn team(db: &SqlitePool, guild: &str, team_id: &str) -> Result<Option<Team>> {
    let found: Option<Team> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {COLUMNS} FROM "Team" WHERE "guildId" = ? AND "id" = ?"#
    )))
    .bind(guild)
    .bind(team_id)
    .fetch_optional(db)
    .await?;
    let Some(mut team) = found else {
        return Ok(None);
    };
    team.members = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT "userId", "role" FROM "TeamMember" WHERE "teamId" = ? ORDER BY {SENIORITY}"#
    )))
    .bind(team_id)
    .fetch_all(db)
    .await?;
    Ok(Some(team))
}

/// Inscrit un membre à la réserve d'un cycle en cours ; `false` sans cycle en
/// cours ici, ou si le membre est déjà titulaire. Un remplaçant peut s'y inscrire.
pub async fn reserve_join(db: &SqlitePool, guild: &str, cycle_id: &str, user: &str, now: DbTime) -> Result<bool> {
    let joined = sqlx::query(
        r#"INSERT INTO "TeamReserve" ("cycleId", "userId", "joinedAt")
           SELECT c."id", ?1, ?2 FROM "Cycle" c
           WHERE c."guildId" = ?3 AND c."id" = ?4 AND c."closedAt" IS NULL
             AND NOT EXISTS (SELECT 1 FROM "TeamMember" m
                             WHERE m."cycleId" = c."id" AND m."userId" = ?1 AND m."role" = 'TITULAIRE')
           ON CONFLICT ("cycleId", "userId") DO UPDATE SET "joinedAt" = "joinedAt""#,
    )
    .bind(user)
    .bind(now)
    .bind(guild)
    .bind(cycle_id)
    .execute(db)
    .await?
    .rows_affected();
    Ok(joined > 0)
}

/// Retire un membre de la réserve ; `false` s'il n'y était pas.
pub async fn reserve_leave(db: &SqlitePool, guild: &str, cycle_id: &str, user: &str) -> Result<bool> {
    let left = sqlx::query(
        r#"DELETE FROM "TeamReserve" WHERE "cycleId" = ?1 AND "userId" = ?2
           AND EXISTS (SELECT 1 FROM "Cycle" WHERE "guildId" = ?3 AND "id" = ?1)"#,
    )
    .bind(cycle_id)
    .bind(user)
    .bind(guild)
    .execute(db)
    .await?
    .rows_affected();
    Ok(left > 0)
}

/// Membres de la réserve d'un cycle, le plus ancien d'abord.
pub async fn reserve(db: &SqlitePool, guild: &str, cycle_id: &str) -> Result<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"SELECT r."userId" FROM "TeamReserve" r JOIN "Cycle" c ON c."id" = r."cycleId"
           WHERE c."guildId" = ? AND r."cycleId" = ? ORDER BY r."joinedAt", r."userId""#,
    )
    .bind(guild)
    .bind(cycle_id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(user,)| user).collect())
}

/// Place la réserve sur les places de titulaire libres : le trio le plus près
/// d'être complet d'abord, les plus anciens de la réserve d'abord. Renvoie les
/// placements (équipe, membre) dans l'ordre où ils ont été faits.
pub async fn autofill(db: &SqlitePool, guild: &str, cycle_id: &str, now: DbTime) -> Result<Vec<(String, String)>> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let open: Option<(i64,)> =
        sqlx::query_as(r#"SELECT 1 FROM "Cycle" WHERE "guildId" = ? AND "id" = ? AND "closedAt" IS NULL"#)
            .bind(guild)
            .bind(cycle_id)
            .fetch_optional(&mut *tx)
            .await?;
    if open.is_none() {
        return Ok(Vec::new());
    }
    let seats: Vec<(String, i64)> = sqlx::query_as(
        r#"SELECT t."id", COUNT(m."userId") AS "titulaires" FROM "Team" t
           LEFT JOIN "TeamMember" m ON m."teamId" = t."id" AND m."role" = 'TITULAIRE'
           WHERE t."guildId" = ? AND t."cycleId" = ?
           GROUP BY t."id" HAVING "titulaires" < ? ORDER BY "titulaires" DESC, t."createdAt", t."id""#,
    )
    .bind(guild)
    .bind(cycle_id)
    .bind(TITULAIRES_MAX)
    .fetch_all(&mut *tx)
    .await?;
    let waiting: Vec<(String,)> = sqlx::query_as(
        r#"SELECT r."userId" FROM "TeamReserve" r WHERE r."cycleId" = ?1
               AND NOT EXISTS (SELECT 1 FROM "TeamMember" m
                               WHERE m."cycleId" = ?1 AND m."userId" = r."userId" AND m."role" = 'TITULAIRE')
               ORDER BY r."joinedAt", r."userId""#,
    )
    .bind(cycle_id)
    .fetch_all(&mut *tx)
    .await?;
    let mut waiting = waiting.into_iter().map(|(user,)| user);
    let mut placed = Vec::new();
    'teams: for (team_id, titulaires) in seats {
        for _ in titulaires..TITULAIRES_MAX {
            let Some(user) = waiting.next() else {
                break 'teams;
            };
            // Un remplaçant de cette équipe inscrit à la réserve y devient titulaire.
            add_member(&mut tx, &team_id, cycle_id, &user, Role::Titulaire, now).await?;
            placed.push((team_id.clone(), user));
        }
    }
    tx.commit().await?;
    Ok(placed)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Renewed {
    Team(Team),
    /// Le cycle visé a déjà une équipe de ce nom (reconduction déjà faite ?).
    NameTaken,
    NoTeam,
    /// Pas de cycle en cours avec cet identifiant sur ce serveur Discord.
    NoCycle,
}

/// Reconduit une équipe dans un autre cycle en cours : même nom, même couleur,
/// même capitaine, mêmes membres. Un titulaire déjà pris ailleurs dans ce
/// cycle y revient en remplaçant.
pub async fn renew(db: &SqlitePool, guild: &str, team_id: &str, to_cycle_id: &str, now: DbTime) -> Result<Renewed> {
    // L'écriture est réservée avant de lire l'équipe : elle ne change plus sous nos pieds.
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let Some(source) = team(db, guild, team_id).await? else {
        return Ok(Renewed::NoTeam);
    };
    let open: Option<(i64,)> =
        sqlx::query_as(r#"SELECT 1 FROM "Cycle" WHERE "guildId" = ? AND "id" = ? AND "closedAt" IS NULL"#)
            .bind(guild)
            .bind(to_cycle_id)
            .fetch_optional(&mut *tx)
            .await?;
    if open.is_none() {
        return Ok(Renewed::NoCycle);
    }
    let taken: Option<(i64,)> =
        sqlx::query_as(r#"SELECT 1 FROM "Team" WHERE "cycleId" = ? AND "name" = ? COLLATE NOCASE"#)
            .bind(to_cycle_id)
            .bind(&source.name)
            .fetch_optional(&mut *tx)
            .await?;
    if taken.is_some() {
        return Ok(Renewed::NameTaken);
    }
    let id = new_id();
    sqlx::query(
        r#"INSERT INTO "Team" ("id", "guildId", "cycleId", "name", "color", "captainId", "createdAt")
           VALUES (?, ?, ?, ?, ?, ?, ?)"#,
    )
    .bind(&id)
    .bind(guild)
    .bind(to_cycle_id)
    .bind(&source.name)
    .bind(source.color)
    .bind(&source.captain_id)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    // L'ancienneté d'origine est gardée : elle décide de la succession du capitaine.
    sqlx::query(
        r#"INSERT INTO "TeamMember" ("teamId", "userId", "cycleId", "role", "joinedAt")
           SELECT ?1, m."userId", ?2,
                  CASE WHEN m."role" = 'TITULAIRE' AND EXISTS (
                      SELECT 1 FROM "TeamMember" o
                      WHERE o."cycleId" = ?2 AND o."userId" = m."userId" AND o."role" = 'TITULAIRE'
                  ) THEN 'REMPLACANT' ELSE m."role" END,
                  m."joinedAt"
           FROM "TeamMember" m WHERE m."teamId" = ?3"#,
    )
    .bind(&id)
    .bind(to_cycle_id)
    .bind(team_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        r#"DELETE FROM "TeamReserve" WHERE "cycleId" = ?1
           AND "userId" IN (SELECT "userId" FROM "TeamMember" WHERE "teamId" = ?2 AND "role" = 'TITULAIRE')"#,
    )
    .bind(to_cycle_id)
    .bind(&id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(match team(db, guild, &id).await? {
        Some(team) => Renewed::Team(team),
        None => Renewed::NoTeam,
    })
}

/// Longueur maximale d'un créneau horaire.
pub const SLOT_MAX: usize = 40;

/// Fixe le créneau horaire habituel d'un membre ; un texte vide le retire.
/// `false` pour un texte trop long.
pub async fn set_slot(db: &SqlitePool, guild: &str, user: &str, slot: &str) -> Result<bool> {
    let slot = slot.trim();
    if slot.chars().count() > SLOT_MAX {
        return Ok(false);
    }
    if slot.is_empty() {
        sqlx::query(r#"DELETE FROM "MemberSlot" WHERE "guildId" = ? AND "userId" = ?"#)
            .bind(guild)
            .bind(user)
            .execute(db)
            .await?;
    } else {
        sqlx::query(
            r#"INSERT INTO "MemberSlot" ("guildId", "userId", "slot") VALUES (?, ?, ?)
               ON CONFLICT ("guildId", "userId") DO UPDATE SET "slot" = excluded."slot""#,
        )
        .bind(guild)
        .bind(user)
        .bind(slot)
        .execute(db)
        .await?;
    }
    Ok(true)
}

/// Créneau horaire habituel de chaque membre qui en a donné un.
pub async fn slots(db: &SqlitePool, guild: &str) -> Result<HashMap<String, String>> {
    let rows: Vec<(String, String)> =
        sqlx::query_as(r#"SELECT "userId", "slot" FROM "MemberSlot" WHERE "guildId" = ?"#)
            .bind(guild)
            .fetch_all(db)
            .await?;
    Ok(rows.into_iter().collect())
}

/// Équipes d'un cycle, dans l'ordre de leur création, avec leurs membres.
pub async fn board(db: &SqlitePool, guild: &str, cycle_id: &str) -> Result<Vec<Team>> {
    let mut teams: Vec<Team> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {COLUMNS} FROM "Team" WHERE "guildId" = ? AND "cycleId" = ? ORDER BY "createdAt", "id""#
    )))
    .bind(guild)
    .bind(cycle_id)
    .fetch_all(db)
    .await?;
    let members: Vec<(String, String, Role)> = sqlx::query_as(
        r#"SELECT m."teamId", m."userId", m."role" FROM "TeamMember" m
           JOIN "Team" t ON t."id" = m."teamId"
           WHERE t."guildId" = ? AND t."cycleId" = ?
           ORDER BY m."role" = 'TITULAIRE' DESC, m."joinedAt", m."userId""#,
    )
    .bind(guild)
    .bind(cycle_id)
    .fetch_all(db)
    .await?;
    for (team_id, user_id, role) in members {
        if let Some(team) = teams.iter_mut().find(|team| team.id == team_id) {
            team.members.push(Member { user_id, role });
        }
    }
    Ok(teams)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::cycle::service::{self as cycles, NewCycle, Opened, WipeSource};

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("equipes-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    fn at(day: i8, hour: i8) -> DbTime {
        crate::util::time::utc(2026, 12, day, hour, 0, 0)
    }

    /// Cycle en cours de `guild` sur `server_id`.
    async fn cycle(db: &SqlitePool, guild: &str, server_id: &str) -> String {
        let new = NewCycle {
            guild,
            server_id,
            server_name: None,
            opened_at: at(1, 17),
            wipe_at: at(8, 17),
            source: WipeSource::Computed,
            by: "lead",
        };
        match cycles::open(db, new, at(1, 18)).await.unwrap() {
            Opened::New(cycle) | Opened::Already(cycle) => cycle.id,
        }
    }

    fn named<'a>(guild: &'a str, cycle_id: &'a str, name: &'a str, captain: &'a str) -> NewTeam<'a> {
        NewTeam { guild, cycle_id, name, color: None, captain }
    }

    /// Tableau réduit à l'essentiel : nom, capitaine, membres avec leur rôle.
    async fn seen(db: &SqlitePool, guild: &str, cycle_id: &str) -> Vec<(String, String, Vec<(String, Role)>)> {
        board(db, guild, cycle_id)
            .await
            .unwrap()
            .into_iter()
            .map(|t| (t.name, t.captain_id, t.members.into_iter().map(|m| (m.user_id, m.role)).collect()))
            .collect()
    }

    async fn founded(db: &SqlitePool, cycle_id: &str, name: &str, captain: &str) -> Team {
        match create(db, named("g1", cycle_id, name, captain), at(2, 9)).await.unwrap() {
            Created::Team(team) => team,
            other => panic!("équipe non créée : {other:?}"),
        }
    }

    /// Membres de l'équipe `name` du serveur Discord g1.
    async fn members_of(db: &SqlitePool, cycle_id: &str, name: &str) -> Vec<(String, Role)> {
        let teams = seen(db, "g1", cycle_id).await;
        teams.into_iter().find(|team| team.0 == name).map(|team| team.2).unwrap_or_default()
    }

    fn roles(members: &[(&str, Role)]) -> Vec<(String, Role)> {
        members.iter().map(|(user, role)| ((*user).to_owned(), *role)).collect()
    }

    #[tokio::test]
    async fn a_team_takes_three_titulaires_and_any_number_of_substitutes() {
        use Role::{Remplacant, Titulaire};
        let (db, dir) = temp_db().await;
        let c = cycle(&db, "g1", "EU-0 1810").await;
        let a = founded(&db, &c, "Alpha", "u1").await;
        let b = founded(&db, &c, "Bravo", "u9").await;
        let join = |team: &Team, user: &'static str, role, hour| {
            let (db, id) = (db.clone(), team.id.clone());
            async move { super::join(&db, "g1", &id, user, role, at(2, hour)).await.unwrap() }
        };

        assert_eq!(join(&a, "u2", Titulaire, 10).await, Joined::Added);
        assert_eq!(join(&a, "u3", Titulaire, 11).await, Joined::Added);
        // Trio complet : plus de place de titulaire, mais autant de remplaçants qu'on veut.
        assert_eq!(join(&a, "u4", Titulaire, 12).await, Joined::Full);
        assert_eq!(join(&a, "u4", Remplacant, 12).await, Joined::Added);
        assert_eq!(join(&a, "u5", Remplacant, 13).await, Joined::Added);
        assert_eq!(
            members_of(&db, &c, "Alpha").await,
            roles(&[("u1", Titulaire), ("u2", Titulaire), ("u3", Titulaire), ("u4", Remplacant), ("u5", Remplacant)])
        );

        // Titulaire d'une seule équipe par cycle, remplaçant d'autant qu'on veut.
        assert_eq!(join(&b, "u2", Titulaire, 14).await, Joined::AlreadyTitulaire);
        assert_eq!(join(&b, "u2", Remplacant, 14).await, Joined::Added);
        assert_eq!(join(&b, "u4", Remplacant, 14).await, Joined::Added);
        // Un remplaçant passe titulaire s'il reste une place ; redemander sa place ne change rien.
        assert_eq!(join(&b, "u4", Titulaire, 15).await, Joined::Added);
        assert_eq!(join(&b, "u4", Titulaire, 15).await, Joined::Added);
        assert_eq!(
            members_of(&db, &c, "Bravo").await,
            roles(&[("u9", Titulaire), ("u4", Titulaire), ("u2", Remplacant)])
        );

        // Équipe inconnue, ou d'un autre serveur Discord.
        assert_eq!(super::join(&db, "g2", &a.id, "u7", Remplacant, at(2, 16)).await.unwrap(), Joined::NoTeam);
        assert_eq!(super::join(&db, "g1", "inconnue", "u7", Remplacant, at(2, 16)).await.unwrap(), Joined::NoTeam);
        // Cycle clos : les équipes sont figées.
        cycles::close(&db, "g1", &c, at(8, 17)).await.unwrap();
        assert_eq!(join(&a, "u7", Remplacant, 18).await, Joined::NoTeam);

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn leaving_hands_the_team_over_or_disbands_it() {
        use Role::{Remplacant, Titulaire};
        let (db, dir) = temp_db().await;
        let c = cycle(&db, "g1", "EU-0 1810").await;
        let team = founded(&db, &c, "Alpha", "u1").await;
        join(&db, "g1", &team.id, "u2", Remplacant, at(2, 10)).await.unwrap();
        join(&db, "g1", &team.id, "u3", Titulaire, at(2, 11)).await.unwrap();
        let leave = |guild: &'static str, user: &'static str| {
            let (db, id) = (db.clone(), team.id.clone());
            async move { super::leave(&db, guild, &id, user).await.unwrap() }
        };

        assert_eq!(leave("g1", "u7").await, Left::NotMember);
        assert_eq!(leave("g2", "u2").await, Left::NotMember);
        // Le capitaine part : le plus ancien titulaire prend la suite, avant un remplaçant plus ancien.
        assert_eq!(leave("g1", "u1").await, Left::CaptainNow("u3".to_owned()));
        assert_eq!(
            seen(&db, "g1", &c).await,
            [("Alpha".to_owned(), "u3".to_owned(), roles(&[("u3", Titulaire), ("u2", Remplacant)]))]
        );
        // Plus de titulaire : le remplaçant devient capitaine.
        assert_eq!(leave("g1", "u3").await, Left::CaptainNow("u2".to_owned()));
        // Un simple membre part sans rien changer d'autre.
        join(&db, "g1", &team.id, "u4", Titulaire, at(2, 12)).await.unwrap();
        assert_eq!(leave("g1", "u4").await, Left::Removed);
        // Le dernier membre part : l'équipe disparaît.
        assert!(matches!(leave("g1", "u2").await, Left::Disbanded(gone) if gone.id == team.id));
        assert!(board(&db, "g1", &c).await.unwrap().is_empty());
        assert_eq!(leave("g1", "u2").await, Left::NotMember);

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_team_changes_captain_name_and_colour() {
        let (db, dir) = temp_db().await;
        let c = cycle(&db, "g1", "EU-0 1810").await;
        let alpha = founded(&db, &c, "Alpha", "u1").await;
        founded(&db, &c, "Bravo", "u9").await;
        join(&db, "g1", &alpha.id, "u2", Role::Remplacant, at(2, 10)).await.unwrap();

        // Le capitaine est un membre de l'équipe, titulaire ou remplaçant.
        assert!(set_captain(&db, "g1", &alpha.id, "u2").await.unwrap());
        assert!(!set_captain(&db, "g1", &alpha.id, "u7").await.unwrap());
        assert!(!set_captain(&db, "g2", &alpha.id, "u1").await.unwrap());
        assert_eq!(team(&db, "g1", &alpha.id).await.unwrap().unwrap().captain_id, "u2");
        assert!(team(&db, "g2", &alpha.id).await.unwrap().is_none());

        assert_eq!(edit(&db, "g1", &alpha.id, " Alpha Prime ", Some(0x00FF_8800)).await.unwrap(), Edited::Done);
        let renamed = team(&db, "g1", &alpha.id).await.unwrap().unwrap();
        assert_eq!(
            (renamed.name.as_str(), renamed.color, renamed.members.len()),
            ("Alpha Prime", Some(0x00FF_8800), 2)
        );
        // Garder son nom en changeant la casse est permis ; prendre celui d'une autre équipe, non.
        assert_eq!(edit(&db, "g1", &alpha.id, "ALPHA PRIME", None).await.unwrap(), Edited::Done);
        assert_eq!(edit(&db, "g1", &alpha.id, "bravo", None).await.unwrap(), Edited::NameTaken);
        assert_eq!(edit(&db, "g1", &alpha.id, "", None).await.unwrap(), Edited::BadName);
        assert_eq!(edit(&db, "g2", &alpha.id, "Autre", None).await.unwrap(), Edited::NoTeam);

        // Suppression : l'équipe et ses inscriptions disparaissent.
        assert!(delete(&db, "g2", &alpha.id).await.unwrap().is_none());
        assert!(delete(&db, "g1", &alpha.id).await.unwrap().is_some_and(|gone| gone.id == alpha.id));
        assert!(team(&db, "g1", &alpha.id).await.unwrap().is_none());
        // Ses anciens titulaires sont libres d'en rejoindre une autre.
        let bravo = &board(&db, "g1", &c).await.unwrap()[0];
        assert_eq!(join(&db, "g1", &bravo.id, "u1", Role::Titulaire, at(2, 12)).await.unwrap(), Joined::Added);

        // Cycle clos : l'équipe est figée pour l'archive, seul le staff peut encore la supprimer.
        cycles::close(&db, "g1", &c, at(8, 17)).await.unwrap();
        assert!(!set_captain(&db, "g1", &bravo.id, "u1").await.unwrap());
        assert_eq!(edit(&db, "g1", &bravo.id, "Autre", None).await.unwrap(), Edited::NoTeam);
        assert_eq!(team(&db, "g1", &bravo.id).await.unwrap().unwrap().captain_id, "u9");
        assert!(delete(&db, "g1", &bravo.id).await.unwrap().is_some());

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn the_reserve_fills_the_open_seats() {
        use Role::Titulaire;
        let (db, dir) = temp_db().await;
        let c = cycle(&db, "g1", "EU-0 1810").await;
        let alpha = founded(&db, &c, "Alpha", "u1").await;
        let bravo = founded(&db, &c, "Bravo", "u2").await;
        join(&db, "g1", &bravo.id, "u3", Titulaire, at(2, 10)).await.unwrap();
        let enlist = |user: &'static str, hour| {
            let (db, c) = (db.clone(), c.clone());
            async move { reserve_join(&db, "g1", &c, user, at(3, hour)).await.unwrap() }
        };

        // La réserve accueille les membres sans place de titulaire, dans l'ordre d'arrivée.
        assert!(enlist("r1", 1).await);
        assert!(enlist("r2", 2).await);
        assert!(enlist("r3", 3).await);
        assert!(enlist("r4", 4).await);
        assert!(enlist("r1", 5).await);
        assert!(!enlist("u1", 6).await);
        assert!(!reserve_join(&db, "g2", &c, "r9", at(3, 7)).await.unwrap());
        assert!(reserve_leave(&db, "g1", &c, "r3").await.unwrap());
        assert!(!reserve_leave(&db, "g1", &c, "r3").await.unwrap());
        assert_eq!(reserve(&db, "g1", &c).await.unwrap(), ["r1", "r2", "r4"]);
        assert!(reserve(&db, "g2", &c).await.unwrap().is_empty());

        // Un remplaçant reste disponible dans la réserve ; une place de titulaire l'en sort.
        join(&db, "g1", &alpha.id, "r4", Role::Remplacant, at(3, 8)).await.unwrap();
        assert_eq!(reserve(&db, "g1", &c).await.unwrap(), ["r1", "r2", "r4"]);
        let charlie = founded(&db, &c, "Charlie", "u8").await;
        join(&db, "g1", &charlie.id, "x1", Role::Remplacant, at(3, 8)).await.unwrap();
        assert!(reserve_join(&db, "g1", &c, "x1", at(3, 0)).await.unwrap());
        assert_eq!(join(&db, "g1", &charlie.id, "x1", Titulaire, at(3, 9)).await.unwrap(), Joined::Added);
        assert_eq!(reserve(&db, "g1", &c).await.unwrap(), ["r1", "r2", "r4"]);
        delete(&db, "g1", &charlie.id).await.unwrap();

        assert!(enlist("r4", 9).await);
        assert!(enlist("r5", 10).await);

        // Complétion : le trio le plus près d'être complet d'abord, les plus anciens de la réserve d'abord.
        let placed = autofill(&db, "g1", &c, at(4, 0)).await.unwrap();
        assert_eq!(
            placed,
            [
                (bravo.id.clone(), "r1".to_owned()),
                (alpha.id.clone(), "r2".to_owned()),
                (alpha.id.clone(), "r4".to_owned())
            ]
        );
        assert_eq!(
            members_of(&db, &c, "Bravo").await,
            roles(&[("u2", Titulaire), ("u3", Titulaire), ("r1", Titulaire)])
        );
        // r4, déjà remplaçant d'Alpha, y garde son ancienneté en passant titulaire.
        assert_eq!(
            members_of(&db, &c, "Alpha").await,
            roles(&[("u1", Titulaire), ("r4", Titulaire), ("r2", Titulaire)])
        );
        // Il ne reste que ceux qui n'ont pas trouvé de place.
        assert_eq!(reserve(&db, "g1", &c).await.unwrap(), ["r5"]);
        assert!(autofill(&db, "g1", &c, at(4, 1)).await.unwrap().is_empty());
        assert!(autofill(&db, "g2", &c, at(4, 1)).await.unwrap().is_empty());

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_team_signs_on_again_for_the_next_cycle() {
        use Role::{Remplacant, Titulaire};
        let (db, dir) = temp_db().await;
        let old = cycle(&db, "g1", "EU-0 1810").await;
        let alpha = founded(&db, &old, "Alpha", "u1").await;
        join(&db, "g1", &alpha.id, "u2", Titulaire, at(2, 10)).await.unwrap();
        join(&db, "g1", &alpha.id, "u3", Remplacant, at(2, 11)).await.unwrap();
        edit(&db, "g1", &alpha.id, "Alpha", Some(0x0012_3456)).await.unwrap();
        set_captain(&db, "g1", &alpha.id, "u2").await.unwrap();
        cycles::close(&db, "g1", &old, at(8, 17)).await.unwrap();

        // Le cycle suivant : u2 y est déjà titulaire ailleurs.
        let next = cycle(&db, "g1", "EU-0 2000").await;
        let solo = founded(&db, &next, "Solo", "u2").await;

        let Renewed::Team(again) = renew(&db, "g1", &alpha.id, &next, at(8, 18)).await.unwrap() else {
            panic!("l'équipe devait être reconduite");
        };
        assert_ne!(again.id, alpha.id);
        assert_eq!((again.name.as_str(), again.color, again.captain_id.as_str()), ("Alpha", Some(0x0012_3456), "u2"));
        // Mêmes membres, mêmes places ; qui est déjà titulaire ailleurs revient en remplaçant.
        assert_eq!(
            members_of(&db, &next, "Alpha").await,
            roles(&[("u1", Titulaire), ("u2", Remplacant), ("u3", Remplacant)])
        );
        assert_eq!(again.members, team(&db, "g1", &again.id).await.unwrap().unwrap().members);
        // L'équipe d'origine reste dans l'archive.
        assert_eq!(team(&db, "g1", &alpha.id).await.unwrap().unwrap().members.len(), 3);

        // Une seule reconduction par cycle ; pas vers un cycle clos, inconnu ou d'un autre serveur Discord.
        assert_eq!(renew(&db, "g1", &alpha.id, &next, at(8, 19)).await.unwrap(), Renewed::NameTaken);
        assert_eq!(renew(&db, "g1", &solo.id, &old, at(8, 19)).await.unwrap(), Renewed::NoCycle);
        assert_eq!(renew(&db, "g1", &solo.id, "inconnu", at(8, 19)).await.unwrap(), Renewed::NoCycle);
        assert_eq!(renew(&db, "g2", &solo.id, &next, at(8, 19)).await.unwrap(), Renewed::NoTeam);

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_member_states_when_they_usually_play() {
        let (db, dir) = temp_db().await;
        assert!(slots(&db, "g1").await.unwrap().is_empty());

        assert!(set_slot(&db, "g1", "u1", " 21 h - 1 h ").await.unwrap());
        assert!(set_slot(&db, "g1", "u2", "le week-end").await.unwrap());
        assert!(set_slot(&db, "g1", "u1", "20 h - minuit").await.unwrap());
        let expected: std::collections::HashMap<String, String> =
            [("u1", "20 h - minuit"), ("u2", "le week-end")].map(|(u, s)| (u.to_owned(), s.to_owned())).into();
        assert_eq!(slots(&db, "g1").await.unwrap(), expected);
        assert!(slots(&db, "g2").await.unwrap().is_empty());

        // Un texte vide retire le créneau ; un texte trop long est refusé.
        assert!(set_slot(&db, "g1", "u2", "").await.unwrap());
        assert!(!set_slot(&db, "g1", "u1", &"x".repeat(SLOT_MAX + 1)).await.unwrap());
        assert_eq!(slots(&db, "g1").await.unwrap().len(), 1);

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_member_founds_a_team_and_leads_it() {
        let (db, dir) = temp_db().await;
        let c = cycle(&db, "g1", "EU-0 1810").await;
        assert!(board(&db, "g1", &c).await.unwrap().is_empty());

        let Created::Team(team) = create(&db, named("g1", &c, " Les Perceurs ", "u1"), at(2, 9)).await.unwrap() else {
            panic!("l'équipe devait être créée");
        };
        assert_eq!((team.name.as_str(), team.captain_id.as_str()), ("Les Perceurs", "u1"));
        assert_eq!(
            seen(&db, "g1", &c).await,
            [("Les Perceurs".to_owned(), "u1".to_owned(), vec![("u1".to_owned(), Role::Titulaire)])]
        );
        // Borné au serveur Discord.
        assert!(board(&db, "g2", &c).await.unwrap().is_empty());

        // Nom déjà pris (à la casse près), fondateur déjà titulaire, cycle d'ailleurs ou clos.
        assert_eq!(create(&db, named("g1", &c, "les perceurs", "u2"), at(2, 9)).await.unwrap(), Created::NameTaken);
        assert_eq!(create(&db, named("g1", &c, "Autre", "u1"), at(2, 9)).await.unwrap(), Created::AlreadyTitulaire);
        assert_eq!(create(&db, named("g2", &c, "Autre", "u2"), at(2, 9)).await.unwrap(), Created::NoCycle);
        assert_eq!(create(&db, named("g1", &c, "  ", "u2"), at(2, 9)).await.unwrap(), Created::BadName);
        cycles::close(&db, "g1", &c, at(8, 17)).await.unwrap();
        assert_eq!(create(&db, named("g1", &c, "Autre", "u2"), at(8, 18)).await.unwrap(), Created::NoCycle);

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
