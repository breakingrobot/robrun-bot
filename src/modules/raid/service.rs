//! Base de l'alerte raid : bases des équipes du cycle, alertes, défenseurs.
//! Toute requête est bornée au serveur (`"guildId"`).

use super::{Outcome, Recent, Spot, districts::Named};
use crate::util::ids::new_id;
use crate::util::time::DbTime;
use anyhow::Result;
use jiff::SignedDuration;
use sqlx::SqlitePool;

const BASE_COLUMNS: &str = r#"b."id", b."teamId", t."name" AS "teamName", b."cycleId", b."district", b."colony",
    b."districtId", d."name" AS "districtName", d."tier" AS "districtTier", b."updatedById", b."updatedAt""#;

/// District nommé d'une base (absent sur une base d'avant les districts nommés).
const DISTRICT_JOIN: &str = r#"LEFT JOIN "District" d ON d."id" = b."districtId" AND d."guildId" = b."guildId""#;

const ALERT_COLUMNS: &str = r#""id", "guildId", "cycleId", "baseId", "teamName", "baseLabel", "raisedById",
    "raisedAt", "warnedCount", "escalatedAt", "messageId", "voiceChannelId", "closedAt", "closedById", "outcome",
    "attacker""#;

/// Base d'une équipe d'un cycle en cours.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Base {
    pub id: String,
    #[sqlx(rename = "teamId")]
    pub team_id: String,
    #[sqlx(rename = "teamName")]
    pub team_name: String,
    #[sqlx(rename = "cycleId")]
    pub cycle_id: String,
    /// Numéro de district des bases d'avant les districts nommés (0 ensuite).
    pub district: i64,
    pub colony: i64,
    #[sqlx(rename = "districtId")]
    pub district_id: Option<String>,
    #[sqlx(rename = "districtName")]
    pub district_name: Option<String>,
    #[sqlx(rename = "districtTier")]
    pub district_tier: Option<i64>,
    #[sqlx(rename = "updatedById")]
    pub updated_by: String,
    #[sqlx(rename = "updatedAt")]
    pub updated_at: DbTime,
}

impl Base {
    pub fn spot(&self) -> Spot {
        let district = match (&self.district_id, &self.district_name, self.district_tier) {
            (Some(id), Some(name), Some(tier)) => Some(Named { id: id.clone(), name: name.clone(), tier }),
            _ => None,
        };
        Spot { district, legacy_district: self.district, colony: self.colony }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Alert {
    pub id: String,
    #[sqlx(rename = "guildId")]
    pub guild_id: String,
    #[sqlx(rename = "cycleId")]
    pub cycle_id: Option<String>,
    #[sqlx(rename = "baseId")]
    pub base_id: Option<String>,
    #[sqlx(rename = "teamName")]
    pub team_name: String,
    #[sqlx(rename = "baseLabel")]
    pub base_label: String,
    #[sqlx(rename = "raisedById")]
    pub raised_by: String,
    #[sqlx(rename = "raisedAt")]
    pub raised_at: DbTime,
    #[sqlx(rename = "warnedCount")]
    pub warned_count: i64,
    #[sqlx(rename = "escalatedAt")]
    pub escalated_at: Option<DbTime>,
    #[sqlx(rename = "messageId")]
    pub message_id: Option<String>,
    #[sqlx(rename = "voiceChannelId")]
    pub voice_channel_id: Option<String>,
    #[sqlx(rename = "closedAt")]
    pub closed_at: Option<DbTime>,
    #[sqlx(rename = "closedById")]
    pub closed_by: Option<String>,
    outcome: Option<String>,
    pub attacker: Option<String>,
}

impl Alert {
    pub fn is_open(&self) -> bool {
        self.closed_at.is_none()
    }

    /// Issue d'une alerte close à la main ; `None` si ouverte ou close d'office.
    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome.as_deref().and_then(Outcome::from_code)
    }

    #[cfg(test)]
    pub fn sample(id: &str, raised_at: DbTime) -> Self {
        Self {
            id: id.to_owned(),
            guild_id: "g1".to_owned(),
            cycle_id: None,
            base_id: Some("b1".to_owned()),
            team_name: "Alpha".to_owned(),
            base_label: "Fall Rock T2 · colonie 12".to_owned(),
            raised_by: "u1".to_owned(),
            raised_at,
            warned_count: 0,
            escalated_at: None,
            message_id: None,
            voice_channel_id: None,
            closed_at: None,
            closed_by: None,
            outcome: None,
            attacker: None,
        }
    }

    #[cfg(test)]
    pub fn close_for_test(&mut self, outcome: Option<Outcome>, attacker: Option<&str>, at: DbTime) {
        self.closed_at = Some(at);
        self.outcome = outcome.map(|o| o.code().to_owned());
        self.attacker = attacker.map(str::to_owned);
    }
}

/// Résultat d'un lancement d'alerte.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Raised {
    New(Alert),
    /// Quelqu'un a lancé l'alerte sur cette base juste avant.
    AlreadyOpen(Alert),
}

/// Résultat d'un « J'arrive ».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Responded {
    Added,
    Already,
    Closed,
    NoAlert,
}

/// Déclare ou corrige la base d'une équipe : district (du référentiel du
/// serveur) et colonie. Plusieurs équipes peuvent partager une colonie. `None`
/// si l'équipe n'est pas de ce serveur ou son cycle est clos.
pub async fn save_base(
    db: &SqlitePool,
    guild: &str,
    team_id: &str,
    (district, colony): (&Named, i64),
    by: &str,
    now: DbTime,
) -> Result<Option<Base>> {
    // Anciennes colonnes "district" (numéro) et "plot" (terrain) : remplies par défaut.
    let done = sqlx::query(
        r#"INSERT INTO "RaidBase" ("id", "guildId", "teamId", "cycleId", "district", "colony", "plot", "districtId",
                                   "updatedById", "updatedAt")
           SELECT ?1, t."guildId", t."id", t."cycleId", 0, ?5, '', ?4, ?6, ?7
           FROM "Team" t JOIN "Cycle" c ON c."id" = t."cycleId" AND c."closedAt" IS NULL
           JOIN "District" d ON d."id" = ?4 AND d."guildId" = t."guildId"
           WHERE t."id" = ?3 AND t."guildId" = ?2
           ON CONFLICT ("teamId") DO UPDATE SET
               "district" = 0, "colony" = excluded."colony", "plot" = '', "districtId" = excluded."districtId",
               "updatedById" = excluded."updatedById", "updatedAt" = excluded."updatedAt""#,
    )
    .bind(new_id())
    .bind(guild)
    .bind(team_id)
    .bind(&district.id)
    .bind(colony)
    .bind(by)
    .bind(now)
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Ok(None);
    }
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {BASE_COLUMNS} FROM "RaidBase" b JOIN "Team" t ON t."id" = b."teamId" {DISTRICT_JOIN}
           WHERE b."guildId" = ? AND b."teamId" = ?"#
    )))
    .bind(guild)
    .bind(team_id)
    .fetch_optional(db)
    .await?)
}

/// Équipe d'un cycle en cours : `None` si elle n'existe pas (ou plus) ici, sinon le district de sa base
/// actuelle (`Some(None)` : pas de base, ou une base d'avant les districts nommés).
pub async fn open_team_district(db: &SqlitePool, guild: &str, team_id: &str) -> Result<Option<Option<String>>> {
    Ok(sqlx::query_scalar(
        r#"SELECT b."districtId" FROM "Team" t
           JOIN "Cycle" c ON c."id" = t."cycleId" AND c."closedAt" IS NULL
           LEFT JOIN "RaidBase" b ON b."teamId" = t."id" AND b."guildId" = t."guildId"
           WHERE t."guildId" = ? AND t."id" = ?"#,
    )
    .bind(guild)
    .bind(team_id)
    .fetch_optional(db)
    .await?)
}

/// Bases des équipes des cycles en cours, dans l'ordre des équipes.
pub async fn bases(db: &SqlitePool, guild: &str) -> Result<Vec<Base>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {BASE_COLUMNS} FROM "RaidBase" b
           JOIN "Team" t ON t."id" = b."teamId" {DISTRICT_JOIN}
           JOIN "Cycle" c ON c."id" = b."cycleId" AND c."closedAt" IS NULL
           WHERE b."guildId" = ? ORDER BY t."createdAt", t."id""#
    )))
    .bind(guild)
    .fetch_all(db)
    .await?)
}

/// Équipes des cycles en cours où `user` est titulaire (il peut déclarer leur base) : identifiant, nom.
pub async fn titular_teams(db: &SqlitePool, guild: &str, user: &str) -> Result<Vec<(String, String)>> {
    Ok(sqlx::query_as(
        r#"SELECT t."id", t."name" FROM "Team" t
           JOIN "TeamMember" m ON m."teamId" = t."id" AND m."userId" = ? AND m."role" = 'TITULAIRE'
           JOIN "Cycle" c ON c."id" = t."cycleId" AND c."closedAt" IS NULL
           WHERE t."guildId" = ? ORDER BY t."createdAt", t."id""#,
    )
    .bind(user)
    .bind(guild)
    .fetch_all(db)
    .await?)
}

/// Bases des équipes de `user` (titulaire ou remplaçant), pour l'alerte en un clic.
pub async fn my_bases(db: &SqlitePool, guild: &str, user: &str) -> Result<Vec<Base>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {BASE_COLUMNS} FROM "RaidBase" b
           JOIN "Team" t ON t."id" = b."teamId" {DISTRICT_JOIN}
           JOIN "TeamMember" m ON m."teamId" = t."id" AND m."userId" = ?
           JOIN "Cycle" c ON c."id" = b."cycleId" AND c."closedAt" IS NULL
           WHERE b."guildId" = ? ORDER BY t."createdAt", t."id""#
    )))
    .bind(user)
    .bind(guild)
    .fetch_all(db)
    .await?)
}

/// Ce que l'anti-abus doit savoir avant une alerte de `user` sur `base_id`.
pub async fn recent(db: &SqlitePool, guild: &str, base_id: &str, user: &str, now: DbTime) -> Result<Recent> {
    let (open, closed): (i64, Option<DbTime>) = sqlx::query_as(
        r#"SELECT COUNT(*) FILTER (WHERE "closedAt" IS NULL), MAX("closedAt")
           FROM "RaidAlert" WHERE "guildId" = ? AND "baseId" = ?"#,
    )
    .bind(guild)
    .bind(base_id)
    .fetch_one(db)
    .await?;
    let raised: Vec<(DbTime,)> = sqlx::query_as(
        r#"SELECT "raisedAt" FROM "RaidAlert" WHERE "guildId" = ? AND "raisedById" = ? AND "raisedAt" > ?
           ORDER BY "raisedAt""#,
    )
    .bind(guild)
    .bind(user)
    .bind(DbTime(now.0 - SignedDuration::from_hours(1)))
    .fetch_all(db)
    .await?;
    Ok(Recent {
        base_open: open > 0,
        base_closed_at: closed,
        raised_last_hour: raised.into_iter().map(|(at,)| at).collect(),
    })
}

async fn open_on(db: &SqlitePool, guild: &str, base_id: &str) -> Result<Option<Alert>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {ALERT_COLUMNS} FROM "RaidAlert" WHERE "guildId" = ? AND "baseId" = ? AND "closedAt" IS NULL"#
    )))
    .bind(guild)
    .bind(base_id)
    .fetch_optional(db)
    .await?)
}

/// Lance une alerte sur une base. L'index unique tranche entre deux clics simultanés.
pub async fn raise(db: &SqlitePool, guild: &str, base: &Base, by: &str, now: DbTime) -> Result<Raised> {
    let id = new_id();
    let inserted = sqlx::query(
        r#"INSERT INTO "RaidAlert" ("id", "guildId", "cycleId", "baseId", "teamName", "baseLabel", "raisedById",
                                    "raisedAt")
           VALUES (?, ?, ?, ?, ?, ?, ?, ?)"#,
    )
    .bind(&id)
    .bind(guild)
    .bind(&base.cycle_id)
    .bind(&base.id)
    .bind(&base.team_name)
    .bind(base.spot().label())
    .bind(by)
    .bind(now)
    .execute(db)
    .await;
    match inserted {
        Ok(_) => {}
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            if let Some(alert) = open_on(db, guild, &base.id).await? {
                return Ok(Raised::AlreadyOpen(alert));
            }
            return Err(sqlx::Error::Database(error).into());
        }
        Err(error) => return Err(error.into()),
    }
    let alert = get(db, guild, &id).await?.ok_or_else(|| anyhow::anyhow!("alerte {id} introuvable après création"))?;
    Ok(Raised::New(alert))
}

pub async fn get(db: &SqlitePool, guild: &str, id: &str) -> Result<Option<Alert>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {ALERT_COLUMNS} FROM "RaidAlert" WHERE "guildId" = ? AND "id" = ?"#
    )))
    .bind(guild)
    .bind(id)
    .fetch_optional(db)
    .await?)
}

/// Alertes ouvertes d'un serveur, la plus récente d'abord.
pub async fn open(db: &SqlitePool, guild: &str) -> Result<Vec<Alert>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {ALERT_COLUMNS} FROM "RaidAlert" WHERE "guildId" = ? AND "closedAt" IS NULL
           ORDER BY "raisedAt" DESC, "id""#
    )))
    .bind(guild)
    .fetch_all(db)
    .await?)
}

/// Alertes closes, la plus récente d'abord.
pub async fn history(db: &SqlitePool, guild: &str, limit: i64) -> Result<Vec<Alert>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {ALERT_COLUMNS} FROM "RaidAlert" WHERE "guildId" = ? AND "closedAt" IS NOT NULL
           ORDER BY "raisedAt" DESC, "id" LIMIT ?"#
    )))
    .bind(guild)
    .bind(limit)
    .fetch_all(db)
    .await?)
}

/// Alertes que la tâche de fond suit, tous serveurs : ouvertes, ou closes avec un vocal.
pub async fn watched_everywhere(db: &SqlitePool) -> Result<Vec<Alert>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {ALERT_COLUMNS} FROM "RaidAlert" WHERE "closedAt" IS NULL OR "voiceChannelId" IS NOT NULL"#
    )))
    .fetch_all(db)
    .await?)
}

pub async fn set_message(db: &SqlitePool, guild: &str, id: &str, message_id: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "RaidAlert" SET "messageId" = ? WHERE "guildId" = ? AND "id" = ?"#)
        .bind(message_id)
        .bind(guild)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Premiers prévenus, et appel au rôle déjà fait si personne n'était en jeu.
pub async fn set_warned(db: &SqlitePool, guild: &str, id: &str, count: usize, escalated: Option<DbTime>) -> Result<()> {
    sqlx::query(
        r#"UPDATE "RaidAlert" SET "warnedCount" = ?, "escalatedAt" = COALESCE(?, "escalatedAt")
           WHERE "guildId" = ? AND "id" = ?"#,
    )
    .bind(i64::try_from(count).unwrap_or(i64::MAX))
    .bind(escalated)
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

/// Note l'appel au rôle ; `false` s'il était déjà fait ou l'alerte close.
pub async fn mark_escalated(db: &SqlitePool, guild: &str, id: &str, now: DbTime) -> Result<bool> {
    let done = sqlx::query(
        r#"UPDATE "RaidAlert" SET "escalatedAt" = ?
           WHERE "guildId" = ? AND "id" = ? AND "escalatedAt" IS NULL AND "closedAt" IS NULL"#,
    )
    .bind(now)
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Annule l'appel au rôle noté par [`mark_escalated`] quand Discord l'a refusé :
/// la tâche de fond le retentera.
pub async fn unmark_escalated(db: &SqlitePool, guild: &str, id: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "RaidAlert" SET "escalatedAt" = NULL WHERE "guildId" = ? AND "id" = ?"#)
        .bind(guild)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Note le vocal ouvert, seulement si l'alerte est encore ouverte.
pub async fn record_voice(db: &SqlitePool, guild: &str, id: &str, channel: &str) -> Result<bool> {
    let done = sqlx::query(
        r#"UPDATE "RaidAlert" SET "voiceChannelId" = ? WHERE "guildId" = ? AND "id" = ? AND "closedAt" IS NULL"#,
    )
    .bind(channel)
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?;
    Ok(done.rows_affected() > 0)
}

pub async fn forget_voice(db: &SqlitePool, guild: &str, id: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "RaidAlert" SET "voiceChannelId" = NULL WHERE "guildId" = ? AND "id" = ?"#)
        .bind(guild)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn respond(db: &SqlitePool, guild: &str, id: &str, user: &str, now: DbTime) -> Result<Responded> {
    let Some(alert) = get(db, guild, id).await? else { return Ok(Responded::NoAlert) };
    if !alert.is_open() {
        return Ok(Responded::Closed);
    }
    let done = sqlx::query(
        r#"INSERT INTO "RaidResponder" ("alertId", "guildId", "userId", "respondedAt") VALUES (?, ?, ?, ?)
           ON CONFLICT ("alertId", "userId") DO NOTHING"#,
    )
    .bind(id)
    .bind(guild)
    .bind(user)
    .bind(now)
    .execute(db)
    .await?;
    Ok(if done.rows_affected() > 0 { Responded::Added } else { Responded::Already })
}

/// Défenseurs d'une alerte, dans l'ordre de leur réponse.
pub async fn responders(db: &SqlitePool, guild: &str, id: &str) -> Result<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"SELECT "userId" FROM "RaidResponder" WHERE "guildId" = ? AND "alertId" = ? ORDER BY "respondedAt", "userId""#,
    )
    .bind(guild)
    .bind(id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(user,)| user).collect())
}

/// Clôt une alerte ouverte. `by` et `outcome` à `None` : close d'office. `None` si elle n'était pas ouverte.
pub async fn close(
    db: &SqlitePool,
    guild: &str,
    id: &str,
    by: Option<&str>,
    outcome: Option<Outcome>,
    attacker: Option<&str>,
    now: DbTime,
) -> Result<Option<Alert>> {
    let attacker = attacker.map(str::trim).filter(|a| !a.is_empty());
    let done = sqlx::query(
        r#"UPDATE "RaidAlert" SET "closedAt" = ?, "closedById" = ?, "outcome" = ?, "attacker" = ?
           WHERE "guildId" = ? AND "id" = ? AND "closedAt" IS NULL"#,
    )
    .bind(now)
    .bind(by)
    .bind(outcome.map(Outcome::code))
    .bind(attacker)
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Ok(None);
    }
    get(db, guild, id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::cycle::service::{self as cycles, NewCycle, Opened, WipeSource};
    use crate::modules::equipes::service::{self as equipes, Created, NewTeam, Role};

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("raid-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    fn at(day: i8, hour: i8, minute: i8) -> DbTime {
        crate::util::time::utc(2026, 12, day, hour, minute, 0)
    }

    /// Cycle en cours de `guild` avec l'équipe « Alpha » (u1 capitaine, u2 titulaire, u3 remplaçant).
    async fn alpha(db: &SqlitePool, guild: &str) -> (String, String) {
        let new = NewCycle {
            guild,
            server_id: "EU-0 1810",
            server_name: None,
            opened_at: at(1, 17, 0),
            wipe_at: at(8, 17, 0),
            source: WipeSource::Computed,
            by: "lead",
        };
        let cycle = match cycles::open(db, new, at(1, 18, 0)).await.unwrap() {
            Opened::New(cycle) | Opened::Already(cycle) => cycle.id,
        };
        let team = NewTeam { guild, cycle_id: &cycle, name: "Alpha", color: None, captain: "u1" };
        let Created::Team(team) = equipes::create(db, team, at(1, 19, 0)).await.unwrap() else { panic!("équipe") };
        equipes::join(db, guild, &team.id, "u2", Role::Titulaire, at(1, 19, 0)).await.unwrap();
        equipes::join(db, guild, &team.id, "u3", Role::Remplacant, at(1, 19, 0)).await.unwrap();
        (cycle, team.id)
    }

    async fn district(db: &SqlitePool, guild: &str, name: &str, tier: i64) -> Named {
        let input = crate::modules::raid::districts::Input { name: name.to_owned(), tier: Some(tier) };
        crate::modules::raid::districts::service::resolve(db, guild, &input, "u1", at(1, 20, 0)).await.unwrap().unwrap()
    }

    #[tokio::test]
    async fn a_team_declares_one_base_and_can_correct_it() {
        let (db, dir) = temp_db().await;
        let (cycle, team) = alpha(&db, "g1").await;
        let (rock, gate) = (district(&db, "g1", "Fall Rock", 2).await, district(&db, "g1", "Iron Gate", 1).await);
        assert_eq!(titular_teams(&db, "g1", "u2").await.unwrap(), vec![(team.clone(), "Alpha".to_owned())]);
        assert!(titular_teams(&db, "g1", "u3").await.unwrap().is_empty(), "un remplaçant ne déclare pas");
        let base = save_base(&db, "g1", &team, (&rock, 12), "u2", at(2, 10, 0)).await.unwrap().unwrap();
        assert_eq!((base.team_name.as_str(), base.cycle_id.as_str()), ("Alpha", &*cycle));
        assert_eq!(base.spot().label(), "Fall Rock T2 · colonie 12");
        let fixed = save_base(&db, "g1", &team, (&gate, 3), "u1", at(2, 11, 0)).await.unwrap().unwrap();
        assert_eq!((fixed.id.as_str(), fixed.updated_by.as_str()), (&*base.id, "u1"));
        assert_eq!(fixed.spot().label(), "Iron Gate T1 · colonie 3");
        assert_eq!(bases(&db, "g1").await.unwrap(), vec![fixed.clone()]);
        assert_eq!(my_bases(&db, "g1", "u3").await.unwrap(), vec![fixed.clone()]);
        // Un autre serveur ne voit ni ne déclare rien sur cette équipe, ni avec un district d'ici.
        assert!(bases(&db, "g2").await.unwrap().is_empty());
        assert_eq!(save_base(&db, "g2", &team, (&rock, 9), "x", at(2, 12, 0)).await.unwrap(), None);
        let elsewhere = district(&db, "g2", "Fall Rock", 2).await;
        assert_eq!(save_base(&db, "g1", &team, (&elsewhere, 9), "u2", at(2, 12, 0)).await.unwrap(), None);
        // Cycle clos : plus de base à déclarer (elle n'apparaîtrait nulle part).
        cycles::close(&db, "g1", &cycle, at(3, 10, 0)).await.unwrap();
        assert_eq!(save_base(&db, "g1", &team, (&rock, 9), "u2", at(3, 11, 0)).await.unwrap(), None);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn two_teams_may_share_a_colony_and_old_bases_stay_readable() {
        let (db, dir) = temp_db().await;
        let (cycle, alpha) = alpha(&db, "g1").await;
        let team = NewTeam { guild: "g1", cycle_id: &cycle, name: "Bravo", color: None, captain: "u4" };
        let Created::Team(bravo) = equipes::create(&db, team, at(1, 19, 0)).await.unwrap() else { panic!("équipe") };
        let rock = district(&db, "g1", "Fall Rock", 2).await;
        save_base(&db, "g1", &alpha, (&rock, 12), "u1", at(2, 10, 0)).await.unwrap().unwrap();
        save_base(&db, "g1", &bravo.id, (&rock, 12), "u4", at(2, 10, 0)).await.unwrap().unwrap();
        let labels: Vec<_> = bases(&db, "g1").await.unwrap().iter().map(|b| b.spot().label()).collect();
        assert_eq!(labels, ["Fall Rock T2 · colonie 12", "Fall Rock T2 · colonie 12"]);
        // Base déclarée avant les districts nommés : district numéroté, terrain, pas de "districtId".
        sqlx::query(r#"UPDATE "RaidBase" SET "district" = 3, "plot" = '7', "districtId" = NULL WHERE "teamId" = ?"#)
            .bind(&bravo.id)
            .execute(&db)
            .await
            .unwrap();
        let old = bases(&db, "g1").await.unwrap().into_iter().find(|b| b.team_id == bravo.id).unwrap();
        assert_eq!(old.spot().label(), "District 3 · colonie 12");
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn one_alert_at_a_time_per_base_with_its_defenders_until_it_closes() {
        let (db, dir) = temp_db().await;
        let (_, team) = alpha(&db, "g1").await;
        let rock = district(&db, "g1", "Fall Rock", 2).await;
        let base = save_base(&db, "g1", &team, (&rock, 12), "u2", at(2, 10, 0)).await.unwrap().unwrap();
        let Raised::New(alert) = raise(&db, "g1", &base, "u3", at(2, 20, 0)).await.unwrap() else { panic!("alerte") };
        assert_eq!((alert.team_name.as_str(), alert.base_label.as_str()), ("Alpha", "Fall Rock T2 · colonie 12"));
        let Raised::AlreadyOpen(same) = raise(&db, "g1", &base, "u1", at(2, 20, 0)).await.unwrap() else {
            panic!("une seule alerte ouverte par base")
        };
        assert_eq!(same.id, alert.id);
        let recent_u3 = recent(&db, "g1", &base.id, "u3", at(2, 20, 5)).await.unwrap();
        assert_eq!((recent_u3.base_open, recent_u3.raised_last_hour.len()), (true, 1));

        assert_eq!(respond(&db, "g1", &alert.id, "u5", at(2, 20, 1)).await.unwrap(), Responded::Added);
        assert_eq!(respond(&db, "g1", &alert.id, "u4", at(2, 20, 2)).await.unwrap(), Responded::Added);
        assert_eq!(respond(&db, "g1", &alert.id, "u5", at(2, 20, 3)).await.unwrap(), Responded::Already);
        assert_eq!(respond(&db, "g2", &alert.id, "u6", at(2, 20, 3)).await.unwrap(), Responded::NoAlert);
        assert_eq!(responders(&db, "g1", &alert.id).await.unwrap(), ["u5", "u4"]);
        assert_eq!(open(&db, "g1").await.unwrap().len(), 1);

        assert_eq!(close(&db, "g2", &alert.id, Some("x"), None, None, at(2, 20, 30)).await.unwrap(), None);
        let closed =
            close(&db, "g1", &alert.id, Some("u5"), Some(Outcome::Repousse), Some(" [TAG] Rivaux "), at(2, 20, 30))
                .await
                .unwrap()
                .unwrap();
        assert_eq!((closed.outcome(), closed.attacker.as_deref()), (Some(Outcome::Repousse), Some("[TAG] Rivaux")));
        assert_eq!(close(&db, "g1", &alert.id, Some("u1"), None, None, at(2, 20, 31)).await.unwrap(), None);
        assert_eq!(respond(&db, "g1", &alert.id, "u6", at(2, 20, 32)).await.unwrap(), Responded::Closed);
        assert_eq!(history(&db, "g1", 10).await.unwrap(), vec![closed.clone()]);
        let after = recent(&db, "g1", &base.id, "u1", at(2, 20, 33)).await.unwrap();
        assert_eq!(
            (after.base_open, after.base_closed_at, after.raised_last_hour.len()),
            (false, Some(at(2, 20, 30)), 0)
        );
        assert!(matches!(raise(&db, "g1", &base, "u1", at(2, 20, 40)).await.unwrap(), Raised::New(_)));
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn the_background_task_escalates_once_and_tracks_the_voice_until_it_is_gone() {
        let (db, dir) = temp_db().await;
        let (_, team) = alpha(&db, "g1").await;
        let rock = district(&db, "g1", "Fall Rock", 2).await;
        let base = save_base(&db, "g1", &team, (&rock, 12), "u2", at(2, 10, 0)).await.unwrap().unwrap();
        let Raised::New(alert) = raise(&db, "g1", &base, "u1", at(2, 20, 0)).await.unwrap() else { panic!("alerte") };
        set_warned(&db, "g1", &alert.id, 2, None).await.unwrap();
        set_message(&db, "g1", &alert.id, "m1").await.unwrap();
        assert!(record_voice(&db, "g1", &alert.id, "v1").await.unwrap());
        assert!(mark_escalated(&db, "g1", &alert.id, at(2, 20, 1)).await.unwrap());
        assert!(!mark_escalated(&db, "g1", &alert.id, at(2, 20, 2)).await.unwrap(), "un seul appel au rôle");
        // Appel refusé par Discord : l'appel redevient à faire, la tâche de fond le retentera.
        unmark_escalated(&db, "g2", &alert.id).await.unwrap();
        assert!(!mark_escalated(&db, "g1", &alert.id, at(2, 20, 2)).await.unwrap(), "borné au serveur");
        unmark_escalated(&db, "g1", &alert.id).await.unwrap();
        assert!(mark_escalated(&db, "g1", &alert.id, at(2, 20, 1)).await.unwrap(), "à refaire");
        let seen = get(&db, "g1", &alert.id).await.unwrap().unwrap();
        assert_eq!(
            (seen.warned_count, seen.escalated_at, seen.message_id.as_deref()),
            (2, Some(at(2, 20, 1)), Some("m1"))
        );

        // Close d'office : sans auteur ni issue ; le vocal reste suivi jusqu'à sa suppression.
        let closed = close(&db, "g1", &alert.id, None, None, None, at(2, 22, 0)).await.unwrap().unwrap();
        assert_eq!((closed.closed_by.as_deref(), closed.outcome()), (None, None));
        assert!(!record_voice(&db, "g1", &alert.id, "v2").await.unwrap(), "pas de vocal sur une alerte close");
        assert_eq!(watched_everywhere(&db).await.unwrap().len(), 1);
        forget_voice(&db, "g1", &alert.id).await.unwrap();
        assert!(watched_everywhere(&db).await.unwrap().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }
}
