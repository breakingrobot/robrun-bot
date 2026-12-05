//! Cycles en base : ouverture, wipe, rappels, clôture, objectifs du jour.

use super::{CYCLE_DAYS, Reminder, reminder_due};
use crate::util::ids::new_id;
use crate::util::time::DbTime;
use anyhow::{Context as _, Result};
use sqlx::SqlitePool;

/// D'où vient l'heure du wipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WipeSource {
    /// Ouverture saisie + 7 jours.
    Computed,
    /// ROB RUN Status.
    Estimate,
    /// Saisie à la main.
    Manual,
}

impl WipeSource {
    pub fn code(self) -> &'static str {
        match self {
            Self::Computed => "calcul",
            Self::Estimate => "estimation",
            Self::Manual => "manuel",
        }
    }

    /// Relit une source stockée ; une valeur inconnue vaut « manuel ».
    pub fn from_code(code: &str) -> Self {
        match code {
            "calcul" => Self::Computed,
            "estimation" => Self::Estimate,
            _ => Self::Manual,
        }
    }
}

/// Cycle du clan sur un serveur de jeu.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Cycle {
    pub id: String,
    #[sqlx(rename = "serverId")]
    pub server_id: String,
    #[sqlx(rename = "serverName")]
    pub server_name: Option<String>,
    #[sqlx(rename = "openedAt")]
    pub opened_at: DbTime,
    #[sqlx(rename = "wipeAt")]
    pub wipe_at: DbTime,
    #[sqlx(rename = "wipeSource")]
    wipe_source: String,
    #[sqlx(rename = "remindedDayAt")]
    pub reminded_day_at: Option<DbTime>,
    #[sqlx(rename = "remindedHourAt")]
    pub reminded_hour_at: Option<DbTime>,
    #[sqlx(rename = "closedAt")]
    pub closed_at: Option<DbTime>,
}

impl Cycle {
    pub fn source(&self) -> WipeSource {
        WipeSource::from_code(&self.wipe_source)
    }

    /// Cycle en cours fabriqué pour les tests de rendu.
    #[cfg(test)]
    pub fn sample(server_id: &str, source: WipeSource, opened_at: DbTime, wipe_at: DbTime) -> Self {
        Self {
            id: format!("c-{server_id}"),
            server_id: server_id.to_owned(),
            server_name: Some("Burning Peak".to_owned()),
            opened_at,
            wipe_at,
            wipe_source: source.code().to_owned(),
            reminded_day_at: None,
            reminded_hour_at: None,
            closed_at: None,
        }
    }
}

/// Cycle à ouvrir.
pub struct NewCycle<'a> {
    pub guild: &'a str,
    /// Forme canonique (`normalize_server_id`).
    pub server_id: &'a str,
    pub server_name: Option<&'a str>,
    pub opened_at: DbTime,
    pub wipe_at: DbTime,
    pub source: WipeSource,
    pub by: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    New(Cycle),
    /// Le clan a déjà un cycle en cours sur ce serveur de jeu.
    Already(Cycle),
}

/// Colonnes de `Cycle`, dans l'ordre attendu par le type.
pub const COLUMNS: &str = r#""id", "serverId", "serverName", "openedAt", "wipeAt", "wipeSource", "remindedDayAt", "remindedHourAt", "closedAt""#;

/// Cycles en cours du serveur Discord, le prochain wipe d'abord.
pub async fn active(db: &SqlitePool, guild: &str) -> Result<Vec<Cycle>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {COLUMNS} FROM "Cycle" WHERE "guildId" = ? AND "closedAt" IS NULL ORDER BY "wipeAt", "createdAt""#
    )))
    .bind(guild)
    .fetch_all(db)
    .await?)
}

async fn active_on(db: &SqlitePool, guild: &str, server_id: &str) -> Result<Option<Cycle>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {COLUMNS} FROM "Cycle" WHERE "guildId" = ? AND "serverId" = ? AND "closedAt" IS NULL"#
    )))
    .bind(guild)
    .bind(server_id)
    .fetch_optional(db)
    .await?)
}

/// Ouvre un cycle, sauf si le clan en a déjà un en cours sur ce serveur de jeu.
pub async fn open(db: &SqlitePool, new: NewCycle<'_>, now: DbTime) -> Result<Opened> {
    // Une seule requête : deux déclarations simultanées n'ouvrent qu'un cycle.
    let inserted = sqlx::query(
        r#"INSERT INTO "Cycle" ("id", "guildId", "serverId", "serverName", "openedAt", "wipeAt", "wipeSource", "createdById", "createdAt")
           SELECT ?, ?, ?, ?, ?, ?, ?, ?, ?
           WHERE NOT EXISTS (SELECT 1 FROM "Cycle" WHERE "guildId" = ? AND "serverId" = ? AND "closedAt" IS NULL)"#,
    )
    .bind(new_id())
    .bind(new.guild)
    .bind(new.server_id)
    .bind(new.server_name)
    .bind(new.opened_at)
    .bind(new.wipe_at)
    .bind(new.source.code())
    .bind(new.by)
    .bind(now)
    .bind(new.guild)
    .bind(new.server_id)
    .execute(db)
    .await?
    .rows_affected()
        > 0;
    let cycle = active_on(db, new.guild, new.server_id).await?.context("cycle introuvable après son ouverture")?;
    Ok(if inserted { Opened::New(cycle) } else { Opened::Already(cycle) })
}

/// Clôt un cycle en cours ; `false` s'il n'existe pas ici ou l'est déjà.
/// Le vote du prochain serveur est commun au clan : il se vide quand le
/// dernier cycle ouvert se clôt, d'où que vienne la clôture.
pub async fn close(db: &SqlitePool, guild: &str, id: &str, now: DbTime) -> Result<bool> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let closed =
        sqlx::query(r#"UPDATE "Cycle" SET "closedAt" = ? WHERE "guildId" = ? AND "id" = ? AND "closedAt" IS NULL"#)
            .bind(now)
            .bind(guild)
            .bind(id)
            .execute(&mut *tx)
            .await?
            .rows_affected();
    if closed == 0 {
        return Ok(false);
    }
    let still_open: Option<(i64,)> =
        sqlx::query_as(r#"SELECT 1 FROM "Cycle" WHERE "guildId" = ? AND "closedAt" IS NULL LIMIT 1"#)
            .bind(guild)
            .fetch_optional(&mut *tx)
            .await?;
    if still_open.is_none() {
        sqlx::query(r#"DELETE FROM "CycleVote" WHERE "guildId" = ?"#).bind(guild).execute(&mut *tx).await?;
        sqlx::query(r#"DELETE FROM "CycleProposal" WHERE "guildId" = ?"#).bind(guild).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(true)
}

/// Cycles clos, le plus récent d'abord (vérifications des tests ; le site pagine à part).
#[cfg(test)]
pub async fn archive(db: &SqlitePool, guild: &str, limit: i64) -> Result<Vec<Cycle>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {COLUMNS} FROM "Cycle" WHERE "guildId" = ? AND "closedAt" IS NOT NULL ORDER BY "closedAt" DESC LIMIT ?"#
    )))
    .bind(guild)
    .bind(limit)
    .fetch_all(db)
    .await?)
}

/// Rappel de wipe à envoyer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DueReminder {
    pub guild_id: String,
    pub cycle: Cycle,
    pub reminder: Reminder,
}

#[derive(sqlx::FromRow)]
struct GuildCycle {
    #[sqlx(rename = "guildId")]
    guild_id: String,
    #[sqlx(flatten)]
    cycle: Cycle,
}

/// Rappels à envoyer à `now`, tous serveurs Discord confondus.
pub async fn due_reminders(db: &SqlitePool, now: DbTime) -> Result<Vec<DueReminder>> {
    // Seuls les cycles à moins d'un jour du wipe peuvent avoir un rappel dû.
    let day_ahead = DbTime(now.0 + Reminder::Day.lead());
    let rows: Vec<GuildCycle> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT "guildId", {COLUMNS} FROM "Cycle"
           WHERE "closedAt" IS NULL AND "wipeAt" > ? AND "wipeAt" <= ? ORDER BY "wipeAt""#
    )))
    .bind(now)
    .bind(day_ahead)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|GuildCycle { guild_id, cycle }| {
            let reminder =
                reminder_due(cycle.wipe_at, now, cycle.reminded_day_at.is_some(), cycle.reminded_hour_at.is_some())?;
            Some(DueReminder { guild_id, cycle, reminder })
        })
        .collect())
}

/// Note qu'un rappel est parti.
pub async fn mark_reminded(db: &SqlitePool, guild: &str, id: &str, reminder: Reminder, now: DbTime) -> Result<()> {
    let column = match reminder {
        Reminder::Day => "remindedDayAt",
        Reminder::Hour => "remindedHourAt",
    };
    sqlx::query(sqlx::AssertSqlSafe(format!(r#"UPDATE "Cycle" SET "{column}" = ? WHERE "guildId" = ? AND "id" = ?"#)))
        .bind(now)
        .bind(guild)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Corrige le wipe d'un cycle en cours (saisie à la main, ou estimation
/// arrivée après coup). `false` si le cycle n'est pas en cours ici, ou si le
/// wipe ne suit pas l'ouverture. Un rappel déjà parti ne repart que si le
/// nouveau wipe sort de sa fenêtre.
pub async fn set_wipe(
    db: &SqlitePool,
    guild: &str,
    id: &str,
    wipe: DbTime,
    source: WipeSource,
    now: DbTime,
) -> Result<bool> {
    let moved = sqlx::query(
        r#"UPDATE "Cycle" SET "wipeAt" = ?1, "wipeSource" = ?2,
               "remindedDayAt" = CASE WHEN ?1 > ?3 THEN NULL ELSE "remindedDayAt" END,
               "remindedHourAt" = CASE WHEN ?1 > ?4 THEN NULL ELSE "remindedHourAt" END
           WHERE "guildId" = ?5 AND "id" = ?6 AND "closedAt" IS NULL AND "openedAt" < ?1"#,
    )
    .bind(wipe)
    .bind(source.code())
    .bind(DbTime(now.0 + Reminder::Day.lead()))
    .bind(DbTime(now.0 + Reminder::Hour.lead()))
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?
    .rows_affected();
    Ok(moved > 0)
}

/// Cycles encore ouverts dont le wipe est passé, avec leur serveur Discord.
pub async fn wiped(db: &SqlitePool, now: DbTime) -> Result<Vec<(String, Cycle)>> {
    let rows: Vec<GuildCycle> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT "guildId", {COLUMNS} FROM "Cycle" WHERE "closedAt" IS NULL AND "wipeAt" <= ? ORDER BY "wipeAt""#
    )))
    .bind(now)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|row| (row.guild_id, row.cycle)).collect())
}

/// Objectifs du jour (1 à 7), dans l'ordre des jours.
pub async fn goals(db: &SqlitePool, guild: &str) -> Result<Vec<(u8, String)>> {
    Ok(sqlx::query_as(r#"SELECT "day", "text" FROM "CycleGoal" WHERE "guildId" = ? ORDER BY "day""#)
        .bind(guild)
        .fetch_all(db)
        .await?)
}

/// Fixe l'objectif d'un jour ; un texte vide le retire. `false` pour un jour
/// hors du cycle.
pub async fn set_goal(db: &SqlitePool, guild: &str, day: u8, text: &str) -> Result<bool> {
    if !(1..=CYCLE_DAYS).contains(&i64::from(day)) {
        return Ok(false);
    }
    let text = text.trim();
    if text.is_empty() {
        sqlx::query(r#"DELETE FROM "CycleGoal" WHERE "guildId" = ? AND "day" = ?"#)
            .bind(guild)
            .bind(day)
            .execute(db)
            .await?;
    } else {
        sqlx::query(
            r#"INSERT INTO "CycleGoal" ("guildId", "day", "text") VALUES (?, ?, ?)
               ON CONFLICT ("guildId", "day") DO UPDATE SET "text" = excluded."text""#,
        )
        .bind(guild)
        .bind(day)
        .bind(text)
        .execute(db)
        .await?;
    }
    Ok(true)
}

/// Propose un serveur de jeu pour le prochain cycle et renvoie l'identifiant
/// de la proposition ; un serveur déjà proposé garde la sienne.
pub async fn propose(
    db: &SqlitePool,
    guild: &str,
    server_id: &str,
    server_name: Option<&str>,
    by: &str,
    now: DbTime,
) -> Result<String> {
    sqlx::query(
        r#"INSERT INTO "CycleProposal" ("id", "guildId", "serverId", "serverName", "proposedById", "createdAt")
           VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT ("guildId", "serverId")
           DO UPDATE SET "serverName" = COALESCE("serverName", excluded."serverName")"#,
    )
    .bind(new_id())
    .bind(guild)
    .bind(server_id)
    .bind(server_name)
    .bind(by)
    .bind(now)
    .execute(db)
    .await?;
    let (id,): (String,) = sqlx::query_as(r#"SELECT "id" FROM "CycleProposal" WHERE "guildId" = ? AND "serverId" = ?"#)
        .bind(guild)
        .bind(server_id)
        .fetch_one(db)
        .await?;
    Ok(id)
}

/// Donne la voix du membre à une proposition (elle quitte la précédente) ;
/// `false` si la proposition n'existe pas sur ce serveur Discord.
pub async fn vote(db: &SqlitePool, guild: &str, user: &str, proposal_id: &str) -> Result<bool> {
    let voted = sqlx::query(
        r#"INSERT INTO "CycleVote" ("guildId", "userId", "proposalId")
           SELECT ?, ?, "id" FROM "CycleProposal" WHERE "guildId" = ? AND "id" = ?
           ON CONFLICT ("guildId", "userId") DO UPDATE SET "proposalId" = excluded."proposalId""#,
    )
    .bind(guild)
    .bind(user)
    .bind(guild)
    .bind(proposal_id)
    .execute(db)
    .await?
    .rows_affected();
    Ok(voted > 0)
}

/// Proposition et ses voix.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Tally {
    pub id: String,
    #[sqlx(rename = "serverId")]
    pub server_id: String,
    #[sqlx(rename = "serverName")]
    pub server_name: Option<String>,
    pub votes: i64,
}

/// Propositions du serveur Discord, la plus votée d'abord.
pub async fn tally(db: &SqlitePool, guild: &str) -> Result<Vec<Tally>> {
    Ok(sqlx::query_as(
        r#"SELECT p."id", p."serverId", p."serverName", COUNT(v."userId") AS "votes"
           FROM "CycleProposal" p LEFT JOIN "CycleVote" v
             ON v."guildId" = p."guildId" AND v."proposalId" = p."id"
           WHERE p."guildId" = ? GROUP BY p."id" ORDER BY "votes" DESC, p."createdAt""#,
    )
    .bind(guild)
    .fetch_all(db)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("cycle-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    fn at(day: i8, hour: i8) -> DbTime {
        crate::util::time::utc(2026, 12, day, hour, 0, 0)
    }

    fn new(server_id: &str) -> NewCycle<'_> {
        NewCycle {
            guild: "g1",
            server_id,
            server_name: Some("Burning Peak"),
            opened_at: at(1, 17),
            wipe_at: at(8, 17),
            source: WipeSource::Computed,
            by: "lead",
        }
    }

    #[tokio::test]
    async fn the_clan_declares_the_server_it_plays_on() {
        let (db, dir) = temp_db().await;
        assert!(active(&db, "g1").await.unwrap().is_empty());

        let Opened::New(cycle) = open(&db, new("EU-0 1810"), at(2, 9)).await.unwrap() else {
            panic!("le cycle devait s'ouvrir");
        };
        assert_eq!(cycle.server_id, "EU-0 1810");
        assert_eq!(cycle.server_name.as_deref(), Some("Burning Peak"));
        assert_eq!((cycle.opened_at, cycle.wipe_at), (at(1, 17), at(8, 17)));
        assert_eq!(cycle.source(), WipeSource::Computed);
        assert_eq!(active(&db, "g1").await.unwrap(), std::slice::from_ref(&cycle));
        // Borné au serveur Discord.
        assert!(active(&db, "g2").await.unwrap().is_empty());

        // Le même serveur de jeu ne s'ouvre pas deux fois ; un autre, si.
        assert_eq!(open(&db, new("EU-0 1810"), at(2, 10)).await.unwrap(), Opened::Already(cycle.clone()));
        assert!(matches!(open(&db, new("EU-0 2000"), at(2, 10)).await.unwrap(), Opened::New(_)));
        assert_eq!(active(&db, "g1").await.unwrap().len(), 2);

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn each_wipe_reminder_goes_out_once() {
        let (db, dir) = temp_db().await;
        let cycle = opened(&db, "EU-0 1810").await;
        let due = |now| {
            let db = db.clone();
            async move {
                let due = due_reminders(&db, now).await.unwrap();
                due.into_iter().map(|d| (d.guild_id, d.cycle.id, d.reminder)).collect::<Vec<_>>()
            }
        };
        let expect = |reminder| vec![("g1".to_owned(), cycle.id.clone(), reminder)];

        assert!(due(at(6, 12)).await.is_empty());
        assert_eq!(due(at(7, 18)).await, expect(Reminder::Day));
        // Le rappel d'un autre serveur Discord ne marque rien ici.
        mark_reminded(&db, "g2", &cycle.id, Reminder::Day, at(7, 18)).await.unwrap();
        assert_eq!(due(at(7, 18)).await, expect(Reminder::Day));
        mark_reminded(&db, "g1", &cycle.id, Reminder::Day, at(7, 18)).await.unwrap();
        assert!(due(at(7, 19)).await.is_empty());

        // Wipe corrigé de peu, toujours à moins d'un jour : le rappel de la veille ne repart pas.
        let manual = WipeSource::Manual;
        assert!(set_wipe(&db, "g1", &cycle.id, at(8, 18), manual, at(7, 19)).await.unwrap());
        assert!(due(at(7, 20)).await.is_empty());
        assert_eq!(due(at(8, 17)).await, expect(Reminder::Hour));
        mark_reminded(&db, "g1", &cycle.id, Reminder::Hour, at(8, 17)).await.unwrap();
        assert!(due(at(8, 17)).await.is_empty());

        // Wipe repoussé au-delà : les rappels repartent pour la nouvelle heure.
        assert!(set_wipe(&db, "g1", &cycle.id, at(10, 17), manual, at(8, 17)).await.unwrap());
        let moved = &active(&db, "g1").await.unwrap()[0];
        assert_eq!((moved.wipe_at, moved.source()), (at(10, 17), WipeSource::Manual));
        assert!(due(at(8, 17)).await.is_empty());
        assert_eq!(due(at(9, 18)).await, expect(Reminder::Day));

        // Un wipe ne précède pas l'ouverture du serveur de jeu.
        assert!(!set_wipe(&db, "g1", &cycle.id, at(1, 17), manual, at(9, 18)).await.unwrap());
        assert_eq!(active(&db, "g1").await.unwrap()[0].wipe_at, at(10, 17));

        // Un cycle clos ne rappelle plus rien.
        close(&db, "g1", &cycle.id, at(9, 19)).await.unwrap();
        assert!(due(at(10, 16)).await.is_empty());
        assert!(!set_wipe(&db, "g1", &cycle.id, at(11, 17), manual, at(9, 19)).await.unwrap());

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn cycles_past_their_wipe_wait_to_be_closed() {
        let (db, dir) = temp_db().await;
        let cycle = opened(&db, "EU-0 1810").await;
        assert!(wiped(&db, at(8, 16)).await.unwrap().is_empty());

        let past = wiped(&db, at(8, 17)).await.unwrap();
        assert_eq!(past.len(), 1);
        assert_eq!((past[0].0.as_str(), past[0].1.id.as_str()), ("g1", cycle.id.as_str()));

        close(&db, "g1", &cycle.id, at(8, 17)).await.unwrap();
        assert!(wiped(&db, at(8, 18)).await.unwrap().is_empty());

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn each_day_of_the_cycle_has_its_goal() {
        let (db, dir) = temp_db().await;
        assert!(goals(&db, "g1").await.unwrap().is_empty());

        assert!(set_goal(&db, "g1", 1, "Base posée, premiers braquages").await.unwrap());
        assert!(set_goal(&db, "g1", 7, "Tout dépenser avant le wipe").await.unwrap());
        assert!(set_goal(&db, "g1", 1, "  Base posée  ").await.unwrap());
        assert_eq!(
            goals(&db, "g1").await.unwrap(),
            [(1, "Base posée".to_owned()), (7, "Tout dépenser avant le wipe".to_owned())]
        );
        assert!(goals(&db, "g2").await.unwrap().is_empty());

        // Un texte vide retire l'objectif ; un jour hors du cycle est refusé.
        assert!(set_goal(&db, "g1", 7, " ").await.unwrap());
        assert_eq!(goals(&db, "g1").await.unwrap().len(), 1);
        assert!(!set_goal(&db, "g1", 0, "x").await.unwrap());
        assert!(!set_goal(&db, "g1", 8, "x").await.unwrap());

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn members_vote_for_the_next_server() {
        let (db, dir) = temp_db().await;
        assert!(tally(&db, "g1").await.unwrap().is_empty());

        let peak = propose(&db, "g1", "EU-0 1810", Some("Burning Peak"), "u1", at(7, 10)).await.unwrap();
        let bay = propose(&db, "g1", "EU-0 2000", None, "u2", at(7, 11)).await.unwrap();
        // Proposer deux fois le même serveur de jeu ne le dédouble pas.
        assert_eq!(propose(&db, "g1", "EU-0 1810", None, "u3", at(7, 12)).await.unwrap(), peak);
        // Un nom donné après coup complète la proposition, sans écraser celui déjà connu.
        assert_eq!(propose(&db, "g1", "EU-0 2000", Some("Looty Bay"), "u3", at(7, 12)).await.unwrap(), bay);
        assert_eq!(propose(&db, "g1", "EU-0 1810", Some("Autre"), "u3", at(7, 12)).await.unwrap(), peak);

        assert!(vote(&db, "g1", "u1", &peak).await.unwrap());
        assert!(vote(&db, "g1", "u2", &peak).await.unwrap());
        assert!(vote(&db, "g1", "u3", &bay).await.unwrap());
        // Une voix par membre : revoter la déplace.
        assert!(vote(&db, "g1", "u2", &bay).await.unwrap());
        // Proposition d'un autre serveur Discord, ou inconnue : refusée.
        assert!(!vote(&db, "g2", "u9", &peak).await.unwrap());
        assert!(!vote(&db, "g1", "u9", "inconnue").await.unwrap());

        let seen: Vec<(String, Option<String>, i64)> =
            tally(&db, "g1").await.unwrap().into_iter().map(|t| (t.server_id, t.server_name, t.votes)).collect();
        assert_eq!(
            seen,
            [
                ("EU-0 2000".to_owned(), Some("Looty Bay".to_owned()), 2),
                ("EU-0 1810".to_owned(), Some("Burning Peak".to_owned()), 1)
            ]
        );

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn the_vote_empties_when_the_last_open_cycle_closes() {
        let (db, dir) = temp_db().await;
        let first = opened(&db, "EU-0 1810").await;
        let second = opened(&db, "EU-0 2000").await;
        let peak = propose(&db, "g1", "EU-0 3000", None, "u1", at(3, 12)).await.unwrap();
        assert!(vote(&db, "g1", "u1", &peak).await.unwrap());

        // Un autre serveur de jeu reste suivi : le vote du clan continue.
        assert!(close(&db, "g1", &first.id, at(8, 17)).await.unwrap());
        assert_eq!(tally(&db, "g1").await.unwrap().len(), 1);

        // Plus aucun cycle ouvert : le vote se vide.
        assert!(close(&db, "g1", &second.id, at(8, 18)).await.unwrap());
        assert!(tally(&db, "g1").await.unwrap().is_empty());

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    async fn opened(db: &SqlitePool, server_id: &str) -> Cycle {
        match open(db, new(server_id), at(2, 9)).await.unwrap() {
            Opened::New(cycle) | Opened::Already(cycle) => cycle,
        }
    }

    #[tokio::test]
    async fn a_closed_cycle_leaves_the_board_for_the_archive() {
        let (db, dir) = temp_db().await;
        let first = opened(&db, "EU-0 1810").await;
        assert!(archive(&db, "g1", 10).await.unwrap().is_empty());

        // Un autre serveur Discord ne clôt pas ce cycle.
        assert!(!close(&db, "g2", &first.id, at(8, 17)).await.unwrap());
        assert!(close(&db, "g1", &first.id, at(8, 17)).await.unwrap());
        // Déjà clos : rien à faire.
        assert!(!close(&db, "g1", &first.id, at(8, 18)).await.unwrap());

        assert!(active(&db, "g1").await.unwrap().is_empty());
        let archived = archive(&db, "g1", 10).await.unwrap();
        assert_eq!(archived.len(), 1);
        assert_eq!((archived[0].id.as_str(), archived[0].closed_at), (first.id.as_str(), Some(at(8, 17))));

        // Le clan peut repartir sur le même serveur de jeu.
        let Opened::New(second) = open(&db, new("EU-0 1810"), at(8, 18)).await.unwrap() else {
            panic!("un nouveau cycle devait s'ouvrir");
        };
        assert_ne!(second.id, first.id);

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
