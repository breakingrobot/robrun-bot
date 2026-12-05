//! Ops en base : création, réponses, absences, clôture, assiduité.

use super::{Kind, Outcome, Reminder, Status};
use crate::util::ids::new_id;
use crate::util::time::{DbTime, TIMEZONE, paris_day_start};
use anyhow::Result;
use chrono::{Days, NaiveDate};
use sqlx::{Sqlite, SqlitePool, Transaction};
use std::collections::HashMap;

const OP_COLUMNS: &str = r#""id", "guildId", "cycleId", "kind", "title", "size", "startsAt", "createdById",
    "messageId", "threadId", "voiceChannelId", "voiceOpenedAt", "remindedHourAt", "remindedQuarterAt",
    "phaseNotified", "closedAt", "outcome", "resultNote""#;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Op {
    pub id: String,
    #[sqlx(rename = "guildId")]
    pub guild_id: String,
    #[sqlx(rename = "cycleId")]
    pub cycle_id: Option<String>,
    kind: String,
    pub title: String,
    pub size: Option<u8>,
    #[sqlx(rename = "startsAt")]
    pub starts_at: DbTime,
    #[sqlx(rename = "createdById")]
    pub created_by: String,
    #[sqlx(rename = "messageId")]
    pub message_id: Option<String>,
    #[sqlx(rename = "threadId")]
    pub thread_id: Option<String>,
    #[sqlx(rename = "voiceChannelId")]
    pub voice_channel_id: Option<String>,
    #[sqlx(rename = "voiceOpenedAt")]
    pub voice_opened_at: Option<DbTime>,
    #[sqlx(rename = "remindedHourAt")]
    pub reminded_hour_at: Option<DbTime>,
    #[sqlx(rename = "remindedQuarterAt")]
    pub reminded_quarter_at: Option<DbTime>,
    #[sqlx(rename = "phaseNotified")]
    pub phase_notified: Option<String>,
    #[sqlx(rename = "closedAt")]
    pub closed_at: Option<DbTime>,
    outcome: Option<String>,
    #[sqlx(rename = "resultNote")]
    pub result_note: Option<String>,
}

impl Op {
    /// Type de l'op ; une valeur inconnue en base vaut « raid » (op libre).
    pub fn kind(&self) -> Kind {
        Kind::from_code(&self.kind).unwrap_or(Kind::Raid)
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome.as_deref().and_then(Outcome::from_code)
    }

    pub fn is_open(&self) -> bool {
        self.closed_at.is_none()
    }

    /// Op ouverte fabriquée pour les tests de rendu.
    #[cfg(test)]
    pub fn sample(id: &str, kind: Kind, title: &str, size: Option<u8>, starts_at: DbTime) -> Self {
        Self {
            id: id.to_owned(),
            guild_id: "g1".to_owned(),
            cycle_id: None,
            kind: kind.code().to_owned(),
            title: title.to_owned(),
            size,
            starts_at,
            created_by: "lieutenant".to_owned(),
            message_id: None,
            thread_id: None,
            voice_channel_id: None,
            voice_opened_at: None,
            reminded_hour_at: None,
            reminded_quarter_at: None,
            phase_notified: None,
            closed_at: None,
            outcome: None,
            result_note: None,
        }
    }

    #[cfg(test)]
    pub fn close_for_test(&mut self, outcome: Outcome, note: Option<&str>) {
        self.closed_at = Some(self.starts_at);
        self.outcome = Some(outcome.code().to_owned());
        self.result_note = note.map(str::to_owned);
    }
}

/// Op à créer.
pub struct NewOp<'a> {
    pub guild: &'a str,
    pub cycle_id: Option<&'a str>,
    pub kind: Kind,
    pub title: &'a str,
    pub size: Option<u8>,
    pub starts_at: DbTime,
    pub by: &'a str,
}

/// Jour (heure de Paris) d'un instant.
pub fn paris_day(at: DbTime) -> NaiveDate {
    at.0.with_timezone(&TIMEZONE).date_naive()
}

/// Bornes UTC `[début, fin[` d'une période de jours inclus, heure de Paris.
fn day_bounds(starts_on: NaiveDate, ends_on: NaiveDate) -> (DbTime, DbTime) {
    let after = ends_on.checked_add_days(Days::new(1)).unwrap_or(ends_on);
    (paris_day_start(starts_on), paris_day_start(after))
}

/// Crée l'op ; les membres absents ce jour-là sont comptés « Absent » d'office.
pub async fn create(db: &SqlitePool, new: NewOp<'_>, now: DbTime) -> Result<Op> {
    let id = new_id();
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    sqlx::query(
        r#"INSERT INTO "Op" ("id", "guildId", "cycleId", "kind", "title", "size", "startsAt", "createdById", "createdAt")
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
    )
    .bind(&id)
    .bind(new.guild)
    .bind(new.cycle_id)
    .bind(new.kind.code())
    .bind(new.title)
    .bind(new.size)
    .bind(new.starts_at)
    .bind(new.by)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    let day = paris_day(new.starts_at).to_string();
    sqlx::query(
        r#"INSERT OR IGNORE INTO "OpResponse" ("opId", "guildId", "userId", "status", "fromAbsence", "respondedAt")
           SELECT DISTINCT ?, "guildId", "userId", 'ABSENT', 1, ? FROM "OpAbsence"
           WHERE "guildId" = ? AND "startsOn" <= ? AND "endsOn" >= ?"#,
    )
    .bind(&id)
    .bind(now)
    .bind(new.guild)
    .bind(&day)
    .bind(&day)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(get(db, new.guild, &id).await?.expect("op tout juste créée"))
}

pub async fn get(db: &SqlitePool, guild: &str, id: &str) -> Result<Option<Op>> {
    Ok(sqlx::query_as(&format!(r#"SELECT {OP_COLUMNS} FROM "Op" WHERE "guildId" = ? AND "id" = ?"#))
        .bind(guild)
        .bind(id)
        .fetch_optional(db)
        .await?)
}

/// Ops ouvertes d'un serveur (à venir ou en cours), de la plus proche à la plus lointaine.
pub async fn open(db: &SqlitePool, guild: &str) -> Result<Vec<Op>> {
    Ok(sqlx::query_as(&format!(
        r#"SELECT {OP_COLUMNS} FROM "Op" WHERE "guildId" = ? AND "closedAt" IS NULL ORDER BY "startsAt", "id""#
    ))
    .bind(guild)
    .fetch_all(db)
    .await?)
}

/// Ops que suit la tâche de fond, tous serveurs : les ouvertes, et les closes
/// dont le vocal n'a pas encore pu être supprimé.
pub async fn watched_everywhere(db: &SqlitePool) -> Result<Vec<Op>> {
    Ok(sqlx::query_as(&format!(
        r#"SELECT {OP_COLUMNS} FROM "Op" WHERE "closedAt" IS NULL OR "voiceChannelId" IS NOT NULL ORDER BY "startsAt""#
    ))
    .fetch_all(db)
    .await?)
}

/// Ops closes d'un serveur, des plus récentes aux plus anciennes.
pub async fn closed(db: &SqlitePool, guild: &str, limit: i64) -> Result<Vec<Op>> {
    Ok(sqlx::query_as(&format!(
        r#"SELECT {OP_COLUMNS} FROM "Op" WHERE "guildId" = ? AND "closedAt" IS NOT NULL
           ORDER BY "startsAt" DESC, "id" LIMIT ?"#
    ))
    .bind(guild)
    .bind(limit)
    .fetch_all(db)
    .await?)
}

/// Retient le message publié de l'op et son fil.
pub async fn set_message(
    db: &SqlitePool,
    guild: &str,
    id: &str,
    message_id: &str,
    thread_id: Option<&str>,
) -> Result<()> {
    sqlx::query(
        r#"UPDATE "Op" SET "messageId" = ?, "threadId" = COALESCE(?, "threadId") WHERE "guildId" = ? AND "id" = ?"#,
    )
    .bind(message_id)
    .bind(thread_id)
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Response {
    #[sqlx(rename = "userId")]
    pub user_id: String,
    pub status: Status,
    #[sqlx(rename = "fromAbsence")]
    pub from_absence: bool,
    #[sqlx(rename = "respondedAt")]
    pub responded_at: DbTime,
}

/// Réponses à une op, dans l'ordre où elles sont arrivées.
pub async fn responses(db: &SqlitePool, guild: &str, op_id: &str) -> Result<Vec<Response>> {
    Ok(sqlx::query_as(
        r#"SELECT "userId", "status", "fromAbsence", "respondedAt" FROM "OpResponse"
           WHERE "guildId" = ? AND "opId" = ? ORDER BY "respondedAt", "userId""#,
    )
    .bind(guild)
    .bind(op_id)
    .fetch_all(db)
    .await?)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Responded {
    Saved,
    /// Op close ou annulée : réponses fermées.
    Closed,
    NoOp,
}

/// Enregistre la réponse d'un membre (elle remplace la précédente, y compris
/// une absence posée d'office).
pub async fn respond(
    db: &SqlitePool,
    guild: &str,
    op_id: &str,
    user: &str,
    status: Status,
    now: DbTime,
) -> Result<Responded> {
    let Some(op) = get(db, guild, op_id).await? else { return Ok(Responded::NoOp) };
    if !op.is_open() {
        return Ok(Responded::Closed);
    }
    sqlx::query(
        r#"INSERT INTO "OpResponse" ("opId", "guildId", "userId", "status", "fromAbsence", "respondedAt")
           VALUES (?, ?, ?, ?, 0, ?)
           ON CONFLICT ("opId", "userId") DO UPDATE SET
               "status" = excluded."status", "fromAbsence" = 0, "respondedAt" = excluded."respondedAt""#,
    )
    .bind(op_id)
    .bind(guild)
    .bind(user)
    .bind(status)
    .bind(now)
    .execute(db)
    .await?;
    Ok(Responded::Saved)
}

/// Clôt l'op avec son issue ; `None` si elle n'existe pas ou est déjà close.
pub async fn close(
    db: &SqlitePool,
    guild: &str,
    id: &str,
    outcome: Outcome,
    note: Option<&str>,
    by: &str,
    now: DbTime,
) -> Result<Option<Op>> {
    let done = sqlx::query(
        r#"UPDATE "Op" SET "closedAt" = ?, "closedById" = ?, "outcome" = ?, "resultNote" = ?
           WHERE "guildId" = ? AND "id" = ? AND "closedAt" IS NULL"#,
    )
    .bind(now)
    .bind(by)
    .bind(outcome.code())
    .bind(note)
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Ok(None);
    }
    get(db, guild, id).await
}

pub async fn mark_reminded(db: &SqlitePool, guild: &str, id: &str, reminder: Reminder, now: DbTime) -> Result<()> {
    let column = match reminder {
        Reminder::Hour => "remindedHourAt",
        Reminder::Quarter => "remindedQuarterAt",
    };
    sqlx::query(&format!(r#"UPDATE "Op" SET "{column}" = ? WHERE "guildId" = ? AND "id" = ?"#))
        .bind(now)
        .bind(guild)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn set_phase_notified(db: &SqlitePool, guild: &str, id: &str, phase: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "Op" SET "phaseNotified" = ? WHERE "guildId" = ? AND "id" = ?"#)
        .bind(phase)
        .bind(guild)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Retient l'ouverture du vocal d'op (`None` : ouverture impossible, pas de
/// nouvel essai), seulement si l'op est encore ouverte : `false` si elle a été
/// close entre-temps (le salon tout juste créé est alors à supprimer).
pub async fn record_voice(db: &SqlitePool, guild: &str, id: &str, channel: Option<&str>, now: DbTime) -> Result<bool> {
    let done = sqlx::query(
        r#"UPDATE "Op" SET "voiceChannelId" = ?, "voiceOpenedAt" = COALESCE("voiceOpenedAt", ?)
           WHERE "guildId" = ? AND "id" = ? AND "closedAt" IS NULL"#,
    )
    .bind(channel)
    .bind(now)
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Retient le vocal d'op créé (`Some`) ou supprimé (`None`). L'heure
/// d'ouverture reste : un vocal supprimé n'est pas recréé.
pub async fn set_voice(db: &SqlitePool, guild: &str, id: &str, channel: Option<&str>, now: DbTime) -> Result<()> {
    sqlx::query(
        r#"UPDATE "Op" SET "voiceChannelId" = ?, "voiceOpenedAt" = COALESCE("voiceOpenedAt", ?)
           WHERE "guildId" = ? AND "id" = ?"#,
    )
    .bind(channel)
    .bind(now)
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Absence {
    pub id: String,
    #[sqlx(rename = "userId")]
    pub user_id: String,
    #[sqlx(rename = "startsOn")]
    pub starts_on: NaiveDate,
    #[sqlx(rename = "endsOn")]
    pub ends_on: NaiveDate,
    pub reason: Option<String>,
}

/// Une absence dure au plus 60 jours.
pub const ABSENCE_MAX_DAYS: i64 = 60;

/// Vérifie une période d'absence ; message d'erreur prêt à afficher.
pub fn check_absence(starts_on: NaiveDate, ends_on: NaiveDate, today: NaiveDate) -> Result<(), String> {
    if ends_on < starts_on {
        return Err("La fin de l'absence est avant son début.".to_owned());
    }
    if ends_on < today {
        return Err("Cette absence est déjà passée.".to_owned());
    }
    if (ends_on - starts_on).num_days() >= ABSENCE_MAX_DAYS {
        return Err(format!("Une absence dure au plus {ABSENCE_MAX_DAYS} jours."));
    }
    Ok(())
}

/// Déclare une absence et l'applique aux ops ouvertes de la période où le
/// membre n'a pas encore répondu. Renvoie l'absence et le nombre d'ops touchées.
pub async fn add_absence(
    db: &SqlitePool,
    guild: &str,
    user: &str,
    starts_on: NaiveDate,
    ends_on: NaiveDate,
    reason: Option<&str>,
    now: DbTime,
) -> Result<(Absence, u64)> {
    let id = new_id();
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    sqlx::query(
        r#"INSERT INTO "OpAbsence" ("id", "guildId", "userId", "startsOn", "endsOn", "reason", "createdAt")
           VALUES (?, ?, ?, ?, ?, ?, ?)"#,
    )
    .bind(&id)
    .bind(guild)
    .bind(user)
    .bind(starts_on.to_string())
    .bind(ends_on.to_string())
    .bind(reason)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    let (from, until) = day_bounds(starts_on, ends_on);
    let applied = sqlx::query(
        r#"INSERT OR IGNORE INTO "OpResponse" ("opId", "guildId", "userId", "status", "fromAbsence", "respondedAt")
           SELECT "id", "guildId", ?, 'ABSENT', 1, ? FROM "Op"
           WHERE "guildId" = ? AND "closedAt" IS NULL AND "startsAt" >= ? AND "startsAt" < ?"#,
    )
    .bind(user)
    .bind(now)
    .bind(guild)
    .bind(from)
    .bind(until)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    tx.commit().await?;
    let absence = Absence { id, user_id: user.to_owned(), starts_on, ends_on, reason: reason.map(str::to_owned) };
    Ok((absence, applied))
}

/// Retire une absence du membre ; les « Absent » posés d'office sur les ops
/// ouvertes qu'aucune autre absence ne couvre disparaissent avec elle.
pub async fn remove_absence(db: &SqlitePool, guild: &str, user: &str, id: &str) -> Result<bool> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let absence: Option<Absence> = sqlx::query_as(
        r#"SELECT "id", "userId", "startsOn", "endsOn", "reason" FROM "OpAbsence"
           WHERE "guildId" = ? AND "userId" = ? AND "id" = ?"#,
    )
    .bind(guild)
    .bind(user)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(absence) = absence else { return Ok(false) };
    sqlx::query(r#"DELETE FROM "OpAbsence" WHERE "guildId" = ? AND "id" = ?"#)
        .bind(guild)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let (from, until) = day_bounds(absence.starts_on, absence.ends_on);
    let auto: Vec<(String, DbTime)> = sqlx::query_as(
        r#"SELECT o."id", o."startsAt" FROM "OpResponse" r JOIN "Op" o ON o."id" = r."opId"
           WHERE r."guildId" = ? AND r."userId" = ? AND r."fromAbsence" = 1 AND o."closedAt" IS NULL
             AND o."startsAt" >= ? AND o."startsAt" < ?"#,
    )
    .bind(guild)
    .bind(user)
    .bind(from)
    .bind(until)
    .fetch_all(&mut *tx)
    .await?;
    for (op_id, starts_at) in auto {
        if !covered(&mut tx, guild, user, paris_day(starts_at)).await? {
            sqlx::query(r#"DELETE FROM "OpResponse" WHERE "guildId" = ? AND "opId" = ? AND "userId" = ?"#)
                .bind(guild)
                .bind(&op_id)
                .bind(user)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    Ok(true)
}

async fn covered(tx: &mut Transaction<'_, Sqlite>, guild: &str, user: &str, day: NaiveDate) -> Result<bool> {
    let day = day.to_string();
    let found: Option<(i64,)> = sqlx::query_as(
        r#"SELECT 1 FROM "OpAbsence" WHERE "guildId" = ? AND "userId" = ? AND "startsOn" <= ? AND "endsOn" >= ?"#,
    )
    .bind(guild)
    .bind(user)
    .bind(&day)
    .bind(&day)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(found.is_some())
}

/// Absences du membre qui ne sont pas encore finies à `today`.
pub async fn absences(db: &SqlitePool, guild: &str, user: &str, today: NaiveDate) -> Result<Vec<Absence>> {
    Ok(sqlx::query_as(
        r#"SELECT "id", "userId", "startsOn", "endsOn", "reason" FROM "OpAbsence"
           WHERE "guildId" = ? AND "userId" = ? AND "endsOn" >= ? ORDER BY "startsOn", "id""#,
    )
    .bind(guild)
    .bind(user)
    .bind(today.to_string())
    .fetch_all(db)
    .await?)
}

/// Absences de tous les membres en cours ou à venir à `today`.
pub async fn all_absences(db: &SqlitePool, guild: &str, today: NaiveDate) -> Result<Vec<Absence>> {
    Ok(sqlx::query_as(
        r#"SELECT "id", "userId", "startsOn", "endsOn", "reason" FROM "OpAbsence"
           WHERE "guildId" = ? AND "endsOn" >= ? ORDER BY "startsOn", "userId""#,
    )
    .bind(guild)
    .bind(today.to_string())
    .fetch_all(db)
    .await?)
}

/// Réponses d'un membre aux ops closes (hors annulées) depuis `since`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub present: u32,
    pub retard: u32,
    pub absent: u32,
}

/// Assiduité : nombre d'ops closes (hors annulées) depuis `since`, et les
/// réponses de chaque membre. Qui n'a pas répondu n'a pas de ligne.
pub async fn attendance(db: &SqlitePool, guild: &str, since: DbTime) -> Result<(u32, HashMap<String, Tally>)> {
    let (ops,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*) FROM "Op" WHERE "guildId" = ? AND "closedAt" IS NOT NULL
           AND "outcome" <> 'ANNULEE' AND "startsAt" >= ?"#,
    )
    .bind(guild)
    .bind(since)
    .fetch_one(db)
    .await?;
    let rows: Vec<(String, Status, i64)> = sqlx::query_as(
        r#"SELECT r."userId", r."status", COUNT(*) FROM "OpResponse" r JOIN "Op" o ON o."id" = r."opId"
           WHERE o."guildId" = ? AND o."closedAt" IS NOT NULL AND o."outcome" <> 'ANNULEE' AND o."startsAt" >= ?
           GROUP BY r."userId", r."status""#,
    )
    .bind(guild)
    .bind(since)
    .fetch_all(db)
    .await?;
    let mut tallies: HashMap<String, Tally> = HashMap::new();
    for (user, status, count) in rows {
        let tally = tallies.entry(user).or_default();
        let count = u32::try_from(count).unwrap_or(u32::MAX);
        match status {
            Status::Present => tally.present = count,
            Status::Retard => tally.retard = count,
            Status::Absent => tally.absent = count,
        }
    }
    Ok((u32::try_from(ops).unwrap_or(u32::MAX), tallies))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone as _;

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("ops-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    fn at(day: u32, hour: u32) -> DbTime {
        DbTime(chrono::Utc.with_ymd_and_hms(2026, 12, day, hour, 0, 0).unwrap())
    }

    fn day(n: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, n).unwrap()
    }

    fn new_op(guild: &str, starts_at: DbTime) -> NewOp<'_> {
        NewOp {
            guild,
            cycle_id: None,
            kind: Kind::Commerce,
            title: "Commerce du port",
            size: Some(6),
            starts_at,
            by: "lieutenant",
        }
    }

    async fn statuses(db: &SqlitePool, guild: &str, op: &str) -> Vec<(String, Status, bool)> {
        responses(db, guild, op).await.unwrap().into_iter().map(|r| (r.user_id, r.status, r.from_absence)).collect()
    }

    #[tokio::test]
    async fn members_answer_and_change_their_mind_until_the_op_closes() {
        let (db, dir) = temp_db().await;
        let op = create(&db, new_op("g1", at(10, 19)), at(9, 12)).await.unwrap();
        assert_eq!((op.kind(), op.size, op.is_open()), (Kind::Commerce, Some(6), true));
        assert_eq!(respond(&db, "g1", &op.id, "u1", Status::Present, at(9, 13)).await.unwrap(), Responded::Saved);
        respond(&db, "g1", &op.id, "u2", Status::Absent, at(9, 14)).await.unwrap();
        respond(&db, "g1", &op.id, "u1", Status::Retard, at(9, 15)).await.unwrap();
        assert_eq!(
            statuses(&db, "g1", &op.id).await,
            [("u2".to_owned(), Status::Absent, false), ("u1".to_owned(), Status::Retard, false)]
        );
        // Un autre serveur ne voit ni ne touche cette op.
        assert_eq!(respond(&db, "g2", &op.id, "u3", Status::Present, at(9, 15)).await.unwrap(), Responded::NoOp);
        assert!(open(&db, "g2").await.unwrap().is_empty());

        let closed = close(&db, "g1", &op.id, Outcome::Reussie, Some("Commerce pris"), "lead", at(10, 20))
            .await
            .unwrap()
            .unwrap();
        assert_eq!((closed.outcome(), closed.result_note.as_deref()), (Some(Outcome::Reussie), Some("Commerce pris")));
        assert_eq!(close(&db, "g1", &op.id, Outcome::Echouee, None, "lead", at(10, 21)).await.unwrap(), None);
        assert_eq!(respond(&db, "g1", &op.id, "u1", Status::Present, at(10, 21)).await.unwrap(), Responded::Closed);
        assert!(open(&db, "g1").await.unwrap().is_empty());
        assert_eq!(super::closed(&db, "g1", 10).await.unwrap().len(), 1);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_declared_absence_marks_the_member_absent_on_every_op_of_the_period() {
        let (db, dir) = temp_db().await;
        let before = create(&db, new_op("g1", at(12, 19)), at(9, 12)).await.unwrap();
        let answered = create(&db, new_op("g1", at(13, 19)), at(9, 12)).await.unwrap();
        let outside = create(&db, new_op("g1", at(16, 19)), at(9, 12)).await.unwrap();
        respond(&db, "g1", &answered.id, "u1", Status::Present, at(9, 13)).await.unwrap();

        let (absence, applied) =
            add_absence(&db, "g1", "u1", day(12), day(14), Some("Vacances"), at(9, 14)).await.unwrap();
        assert_eq!(applied, 1, "une réponse déjà donnée reste");
        assert_eq!(statuses(&db, "g1", &before.id).await, [("u1".to_owned(), Status::Absent, true)]);
        assert_eq!(statuses(&db, "g1", &answered.id).await, [("u1".to_owned(), Status::Present, false)]);
        assert!(statuses(&db, "g1", &outside.id).await.is_empty());

        // Une op créée ensuite dans la période le compte absent aussi.
        let later = create(&db, new_op("g1", at(14, 22)), at(9, 15)).await.unwrap();
        assert_eq!(statuses(&db, "g1", &later.id).await, [("u1".to_owned(), Status::Absent, true)]);
        // Le 14 à 23 h 30 UTC, c'est déjà le 15 à Paris : hors période.
        let next_day =
            create(&db, new_op("g1", DbTime(at(14, 23).0 + chrono::Duration::minutes(30))), at(9, 15)).await.unwrap();
        assert!(statuses(&db, "g1", &next_day.id).await.is_empty());

        assert_eq!(absences(&db, "g1", "u1", day(10)).await.unwrap(), std::slice::from_ref(&absence));
        assert!(absences(&db, "g1", "u1", day(15)).await.unwrap().is_empty());
        assert!(absences(&db, "g2", "u1", day(10)).await.unwrap().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn removing_an_absence_removes_only_what_it_alone_set() {
        let (db, dir) = temp_db().await;
        let op12 = create(&db, new_op("g1", at(12, 19)), at(9, 12)).await.unwrap();
        let op13 = create(&db, new_op("g1", at(13, 19)), at(9, 12)).await.unwrap();
        let (long, _) = add_absence(&db, "g1", "u1", day(12), day(13), None, at(9, 13)).await.unwrap();
        add_absence(&db, "g1", "u1", day(13), day(13), None, at(9, 13)).await.unwrap();
        // Le membre confirme son absence au 12 de lui-même : elle n'est plus « d'office ».
        respond(&db, "g1", &op12.id, "u1", Status::Absent, at(9, 14)).await.unwrap();

        assert!(!remove_absence(&db, "g1", "u2", &long.id).await.unwrap(), "pas la sienne");
        assert!(remove_absence(&db, "g1", "u1", &long.id).await.unwrap());
        assert_eq!(statuses(&db, "g1", &op12.id).await, [("u1".to_owned(), Status::Absent, false)]);
        assert_eq!(statuses(&db, "g1", &op13.id).await, [("u1".to_owned(), Status::Absent, true)], "encore couvert");
        assert_eq!(absences(&db, "g1", "u1", day(1)).await.unwrap().len(), 1);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn an_absence_period_must_make_sense() {
        assert_eq!(check_absence(day(12), day(14), day(10)), Ok(()));
        assert_eq!(check_absence(day(14), day(12), day(10)).unwrap_err(), "La fin de l'absence est avant son début.");
        assert_eq!(check_absence(day(1), day(5), day(10)).unwrap_err(), "Cette absence est déjà passée.");
        assert!(check_absence(day(1), day(10), day(10)).is_ok(), "en cours");
        let far = day(1).checked_add_days(Days::new(60)).unwrap();
        assert!(check_absence(day(1), far, day(1)).is_err());
    }

    #[tokio::test]
    async fn attendance_counts_closed_ops_but_not_cancelled_ones() {
        let (db, dir) = temp_db().await;
        for (n, outcome) in [(10, Outcome::Reussie), (11, Outcome::Echouee), (12, Outcome::Annulee)] {
            let op = create(&db, new_op("g1", at(n, 19)), at(9, 12)).await.unwrap();
            respond(&db, "g1", &op.id, "u1", Status::Present, at(9, 13)).await.unwrap();
            if n == 11 {
                respond(&db, "g1", &op.id, "u2", Status::Retard, at(9, 13)).await.unwrap();
            }
            close(&db, "g1", &op.id, outcome, None, "lead", at(n, 21)).await.unwrap();
        }
        create(&db, new_op("g1", at(13, 19)), at(9, 12)).await.unwrap();
        let (ops, tallies) = attendance(&db, "g1", at(1, 0)).await.unwrap();
        assert_eq!(ops, 2);
        assert_eq!(tallies["u1"], Tally { present: 2, retard: 0, absent: 0 });
        assert_eq!(tallies["u2"], Tally { present: 0, retard: 1, absent: 0 });
        assert_eq!(attendance(&db, "g1", at(11, 0)).await.unwrap().0, 1);
        assert_eq!(attendance(&db, "g2", at(1, 0)).await.unwrap().0, 0);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn the_background_task_state_is_kept_per_op() {
        let (db, dir) = temp_db().await;
        let op = create(&db, new_op("g1", at(10, 19)), at(9, 12)).await.unwrap();
        mark_reminded(&db, "g1", &op.id, Reminder::Hour, at(10, 18)).await.unwrap();
        set_phase_notified(&db, "g1", &op.id, "pause").await.unwrap();
        assert!(record_voice(&db, "g1", &op.id, Some("555"), at(10, 18)).await.unwrap());
        set_voice(&db, "g1", &op.id, None, at(10, 23)).await.unwrap();
        set_message(&db, "g1", &op.id, "777", Some("888")).await.unwrap();
        let op = get(&db, "g1", &op.id).await.unwrap().unwrap();
        assert_eq!(op.reminded_hour_at, Some(at(10, 18)));
        assert_eq!(op.reminded_quarter_at, None);
        assert_eq!(op.phase_notified.as_deref(), Some("pause"));
        assert_eq!((op.voice_channel_id, op.voice_opened_at), (None, Some(at(10, 18))));
        assert_eq!((op.message_id.as_deref(), op.thread_id.as_deref()), (Some("777"), Some("888")));
        assert_eq!(watched_everywhere(&db).await.unwrap().len(), 1);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_voice_opened_after_the_closing_is_not_recorded_and_a_kept_voice_stays_watched() {
        let (db, dir) = temp_db().await;
        let op = create(&db, new_op("g1", at(10, 19)), at(9, 12)).await.unwrap();
        assert!(record_voice(&db, "g1", &op.id, Some("555"), at(10, 18)).await.unwrap());
        close(&db, "g1", &op.id, Outcome::Reussie, None, "lead", at(10, 20)).await.unwrap();
        // Suppression du vocal impossible à la clôture : l'op reste suivie par la tâche.
        assert_eq!(watched_everywhere(&db).await.unwrap().len(), 1);
        assert!(!record_voice(&db, "g1", &op.id, Some("556"), at(10, 20)).await.unwrap(), "op déjà close");
        set_voice(&db, "g1", &op.id, None, at(10, 21)).await.unwrap();
        assert!(watched_everywhere(&db).await.unwrap().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }
}
