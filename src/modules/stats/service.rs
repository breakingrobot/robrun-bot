//! Stats en base : chiffres de chaque membre sur une période, années de prison,
//! temps total relevé sur Steam, résultats collectifs. Tout est lu dans les tables des autres modules
//! (sessions de jeu, ops, alertes raid), borné au serveur et à la période.

use super::{Figures, may_declare, parse_years};
use crate::context::Ctx;
use crate::modules::cycle::{
    panel::server_label,
    service::{COLUMNS, Cycle},
};
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;
use std::collections::{HashMap, HashSet};
use twilight_model::id::{Id, marker::GuildMarker};

/// Refus quand le cycle n'existe pas sur ce serveur.
pub const NO_CYCLE: &str = "Ce cycle n'existe pas sur ce serveur : choisis-en un dans la liste.";
/// Aucun cycle où déclarer.
pub const NO_DECLARABLE: &str = "Aucun cycle en cours ni clos depuis moins de 48 h : rien à déclarer pour l'instant.";

/// Membres actuels du clan (rôle membre, lieutenant ou lead), lus dans le
/// cache du bot. Personne d'autre n'apparaît dans les classements.
pub fn clan(ctx: &Ctx, guild_id: Id<GuildMarker>, roles: &crate::modules::permissions::Roles) -> HashSet<String> {
    let Some(ids) = ctx.cache.guild_members(guild_id) else {
        return HashSet::new();
    };
    ids.iter()
        .filter_map(|id| {
            let member = ctx.cache.member(guild_id, *id)?;
            let held: Vec<String> = member.roles().iter().map(ToString::to_string).collect();
            roles.in_group(&held).then(|| id.to_string())
        })
        .collect()
}

/// Comme [`clan`], rôles des rangs lus en base.
pub async fn clan_of(ctx: &Ctx, guild_id: Id<GuildMarker>) -> Result<HashSet<String>> {
    let roles = crate::modules::permissions::service::roles(&ctx.db, &guild_id.to_string()).await?;
    Ok(clan(ctx, guild_id, &roles))
}

/// Après une déclaration : la page « Classements » du site se recharge (elle
/// suit le sujet « cycles » du direct) et le panneau des classements suit, en
/// tâche de fond.
pub fn changed(ctx: &crate::context::Context, guild: &str) {
    ctx.events.publish(guild, crate::events::Topic::Cycles);
    super::panel::request(guild);
}

/// Libellé d'une période : `Cycle EU-0 1810 · Burning Peak` ou `Tous les temps`.
pub fn period_label(cycle: Option<&Cycle>) -> String {
    match cycle {
        Some(cycle) => format!("Cycle {}", server_label(&cycle.server_id, cycle.server_name.as_deref())),
        None => "Tous les temps".to_owned(),
    }
}

/// Période d'un classement : `cycle` pour un cycle (années de prison de ce
/// cycle), `None` pour tous les temps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Period {
    pub from: DbTime,
    pub to: DbTime,
    pub cycle_id: Option<String>,
}

impl Period {
    /// Depuis toujours jusqu'à `now`.
    pub fn all_time(now: DbTime) -> Self {
        Self { from: DbTime(jiff::Timestamp::UNIX_EPOCH), to: now, cycle_id: None }
    }

    /// Un cycle, de son ouverture à son wipe (voir [`super::window`]).
    pub fn cycle(cycle: &Cycle, now: DbTime) -> Self {
        let (from, to) = super::window(cycle, now);
        Self { from, to, cycle_id: Some(cycle.id.clone()) }
    }
}

/// Chiffres de chaque membre ayant quelque chose sur la période. Les alertes
/// classées « fausse alerte » ne comptent pas comme défenses.
pub async fn figures(db: &SqlitePool, guild: &str, period: &Period) -> Result<HashMap<String, Figures>> {
    let mut all: HashMap<String, Figures> = HashMap::new();
    let (from, to) = (period.from, period.to);

    // Temps de jeu : sessions coupées aux bornes ; une session en cours compte
    // jusqu'à la dernière fois où le membre a été vu en jeu.
    let sessions: Vec<(String, DbTime, DbTime)> = sqlx::query_as(
        r#"SELECT "userId", "startedAt", COALESCE("endedAt", "lastSeenAt") FROM "PlaySession"
           WHERE "guildId" = ? AND "startedAt" < ? AND COALESCE("endedAt", "lastSeenAt") > ?"#,
    )
    .bind(guild)
    .bind(to)
    .bind(from)
    .fetch_all(db)
    .await?;
    for (user, start, end) in sessions {
        let seconds = (end.0.min(to.0) - start.0.max(from.0)).as_secs().max(0);
        all.entry(user).or_default().playtime += seconds;
    }

    // Assiduité : Présent ou Retard aux ops closes, hors annulées, de la période.
    let attended: Vec<(String, i64)> = sqlx::query_as(
        r#"SELECT r."userId", COUNT(*) FROM "OpResponse" r
           JOIN "Op" o ON o."id" = r."opId" AND o."guildId" = r."guildId"
           WHERE o."guildId" = ? AND o."closedAt" IS NOT NULL AND o."outcome" <> 'ANNULEE'
             AND o."startsAt" >= ? AND o."startsAt" < ? AND r."status" IN ('PRESENT', 'RETARD')
           GROUP BY r."userId""#,
    )
    .bind(guild)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await?;
    for (user, count) in attended {
        all.entry(user).or_default().ops_attended = count;
    }

    // « J'arrive » : délai depuis le lancement de l'alerte.
    let responses: Vec<(String, DbTime, DbTime)> = sqlx::query_as(
        r#"SELECT r."userId", a."raisedAt", r."respondedAt" FROM "RaidResponder" r
           JOIN "RaidAlert" a ON a."id" = r."alertId" AND a."guildId" = r."guildId"
           WHERE a."guildId" = ? AND a."raisedAt" >= ? AND a."raisedAt" < ?
             AND COALESCE(a."outcome", '') <> 'FAUSSE_ALERTE'
           ORDER BY r."respondedAt""#,
    )
    .bind(guild)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await?;
    for (user, raised, responded) in responses {
        all.entry(user).or_default().responses.push((responded.0 - raised.0).as_secs().max(0));
    }

    // Années de prison : celles du cycle, ou toutes.
    let jail: Vec<(String, i64)> = match &period.cycle_id {
        Some(cycle) => {
            sqlx::query_as(r#"SELECT "userId", "years" FROM "JailDeclaration" WHERE "guildId" = ? AND "cycleId" = ?"#)
                .bind(guild)
                .bind(cycle)
                .fetch_all(db)
                .await?
        }
        None => {
            sqlx::query_as(
                r#"SELECT "userId", SUM("years") FROM "JailDeclaration" WHERE "guildId" = ? GROUP BY "userId""#,
            )
            .bind(guild)
            .fetch_all(db)
            .await?
        }
    };
    for (user, years) in jail {
        all.entry(user).or_default().jail_years = years;
    }

    // Temps total relevé sur Steam : le dernier relevé, quelle que soit la
    // période ; ni détails de jeu privés, ni compte masqué aux autres membres.
    for (user, reading) in crate::modules::steam::playtime::readings(db, guild).await? {
        if let Some(total) = steam_total(&reading, false) {
            all.entry(user).or_default().steam_total = Some(total);
        }
    }
    Ok(all)
}

/// Temps total Steam d'un relevé, en secondes : rien si les détails de jeu
/// sont privés, ni pour un compte masqué aux autres, sauf sur sa propre fiche
/// (`own`).
pub fn steam_total(reading: &crate::modules::steam::playtime::Reading, own: bool) -> Option<i64> {
    if reading.private || (reading.hidden && !own) {
        return None;
    }
    reading.total_minutes.map(|minutes| minutes * 60)
}

/// Résultats du clan sur une période : ops closes et alertes closes par issue.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Collective {
    pub ops_won: i64,
    pub ops_lost: i64,
    pub alerts_repelled: i64,
    pub alerts_raided: i64,
    pub false_alarms: i64,
}

pub async fn collective(db: &SqlitePool, guild: &str, period: &Period) -> Result<Collective> {
    let ops: Vec<(String, i64)> = sqlx::query_as(
        r#"SELECT "outcome", COUNT(*) FROM "Op" WHERE "guildId" = ? AND "closedAt" IS NOT NULL
           AND "outcome" IS NOT NULL AND "startsAt" >= ? AND "startsAt" < ? GROUP BY "outcome""#,
    )
    .bind(guild)
    .bind(period.from)
    .bind(period.to)
    .fetch_all(db)
    .await?;
    let alerts: Vec<(String, i64)> = sqlx::query_as(
        r#"SELECT "outcome", COUNT(*) FROM "RaidAlert" WHERE "guildId" = ? AND "closedAt" IS NOT NULL
           AND "outcome" IS NOT NULL AND "raisedAt" >= ? AND "raisedAt" < ? GROUP BY "outcome""#,
    )
    .bind(guild)
    .bind(period.from)
    .bind(period.to)
    .fetch_all(db)
    .await?;
    let mut out = Collective::default();
    for (outcome, count) in ops.into_iter().chain(alerts) {
        match outcome.as_str() {
            "REUSSIE" => out.ops_won += count,
            "ECHOUEE" => out.ops_lost += count,
            "REPOUSSE" => out.alerts_repelled += count,
            "RAIDEE" => out.alerts_raided += count,
            "FAUSSE_ALERTE" => out.false_alarms += count,
            _ => {}
        }
    }
    Ok(out)
}

/// Cycles proposés au choix : en cours, puis les derniers clos.
pub async fn cycles(db: &SqlitePool, guild: &str, limit: i64) -> Result<Vec<Cycle>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {COLUMNS} FROM "Cycle" WHERE "guildId" = ?
           ORDER BY "closedAt" IS NOT NULL, COALESCE("closedAt", "wipeAt") DESC, "id" LIMIT ?"#
    )))
    .bind(guild)
    .bind(limit)
    .fetch_all(db)
    .await?)
}

pub async fn cycle(db: &SqlitePool, guild: &str, id: &str) -> Result<Option<Cycle>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {COLUMNS} FROM "Cycle" WHERE "guildId" = ? AND "id" = ?"#
    )))
    .bind(guild)
    .bind(id)
    .fetch_optional(db)
    .await?)
}

/// Années déclarées par un membre pour un cycle.
pub async fn declared(db: &SqlitePool, guild: &str, cycle_id: &str, user: &str) -> Result<Option<i64>> {
    let row: Option<(i64,)> = sqlx::query_as(
        r#"SELECT "years" FROM "JailDeclaration" WHERE "guildId" = ? AND "cycleId" = ? AND "userId" = ?"#,
    )
    .bind(guild)
    .bind(cycle_id)
    .bind(user)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|(years,)| years))
}

/// Déclaration d'années de prison (vérifiée par `parse_years`).
pub struct Declaration<'a> {
    pub guild: &'a str,
    pub cycle_id: &'a str,
    pub user: &'a str,
    pub years: i64,
    pub by: &'a str,
}

/// Enregistre ou remplace une déclaration ; 0 an l'efface. Le cycle doit
/// appartenir au serveur. Renvoie les années d'avant.
pub async fn declare(db: &SqlitePool, new: Declaration<'_>, now: DbTime) -> Result<Option<i64>> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let before: Option<(i64,)> = sqlx::query_as(
        r#"SELECT "years" FROM "JailDeclaration" WHERE "guildId" = ? AND "cycleId" = ? AND "userId" = ?"#,
    )
    .bind(new.guild)
    .bind(new.cycle_id)
    .bind(new.user)
    .fetch_optional(&mut *tx)
    .await?;
    if new.years <= 0 {
        sqlx::query(r#"DELETE FROM "JailDeclaration" WHERE "guildId" = ? AND "cycleId" = ? AND "userId" = ?"#)
            .bind(new.guild)
            .bind(new.cycle_id)
            .bind(new.user)
            .execute(&mut *tx)
            .await?;
    } else {
        sqlx::query(
            r#"INSERT INTO "JailDeclaration" ("cycleId", "guildId", "userId", "years", "declaredById", "declaredAt")
               SELECT "id", "guildId", ?, ?, ?, ? FROM "Cycle" WHERE "id" = ? AND "guildId" = ?
               ON CONFLICT ("cycleId", "userId") DO UPDATE SET
                 "years" = excluded."years", "declaredById" = excluded."declaredById",
                 "declaredAt" = excluded."declaredAt""#,
        )
        .bind(new.user)
        .bind(new.years)
        .bind(new.by)
        .bind(now)
        .bind(new.cycle_id)
        .bind(new.guild)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(before.map(|(years,)| years))
}

/// Déclaration demandée depuis Discord ou le site. Les droits (`stats.declarer`,
/// `stats.gerer` pour quelqu'un d'autre) et la garde membre sont vérifiés avant.
pub struct Submission<'a> {
    pub guild: &'a str,
    pub cycle_id: &'a str,
    pub user: &'a str,
    pub years: i64,
    pub by: &'a str,
    /// `stats.gerer` : corrige hors délai.
    pub manager: bool,
}

/// Déclaration enregistrée : le cycle et les années d'avant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Submitted {
    pub cycle: Cycle,
    pub before: Option<i64>,
    pub years: i64,
}

/// Vérifie (années, cycle du serveur, délai) puis enregistre. `Err` : refus à montrer.
pub async fn submit(db: &SqlitePool, new: Submission<'_>, now: DbTime) -> Result<Result<Submitted, String>> {
    let years = match parse_years(new.years) {
        Ok(years) => years,
        Err(message) => return Ok(Err(message)),
    };
    let Some(cycle) = cycle(db, new.guild, new.cycle_id).await? else {
        return Ok(Err(NO_CYCLE.to_owned()));
    };
    if let Err(message) = may_declare(&cycle, new.manager, now) {
        return Ok(Err(message));
    }
    let declaration = Declaration { guild: new.guild, cycle_id: &cycle.id, user: new.user, years, by: new.by };
    let before = declare(db, declaration, now).await?;
    Ok(Ok(Submitted { cycle, before, years }))
}

/// Cycles où un membre peut déclarer : en cours (wipe le plus proche d'abord),
/// puis clos depuis moins de 48 h (le plus récent d'abord).
pub async fn declarable(db: &SqlitePool, guild: &str, now: DbTime) -> Result<Vec<Cycle>> {
    let mut listed: Vec<Cycle> =
        cycles(db, guild, 20).await?.into_iter().filter(|cycle| may_declare(cycle, false, now).is_ok()).collect();
    listed.sort_by_key(|cycle| match cycle.closed_at {
        None => (0, cycle.wipe_at.unix(), cycle.id.clone()),
        Some(closed) => (1, -closed.unix(), cycle.id.clone()),
    });
    Ok(listed)
}

/// Distinctions d'un cycle, parmi les membres `clan`.
pub async fn awards_of(
    db: &SqlitePool,
    guild: &str,
    cycle: &Cycle,
    clan: &HashSet<String>,
    now: DbTime,
) -> Result<Vec<super::Award>> {
    let figures = figures(db, guild, &Period::cycle(cycle, now)).await?;
    Ok(super::awards(&figures, clan))
}

/// Distinctions d'un cycle pour son bilan, déjà rédigées.
pub async fn award_lines(
    db: &SqlitePool,
    guild: &str,
    cycle: &Cycle,
    clan: &HashSet<String>,
    now: DbTime,
) -> Result<Vec<String>> {
    Ok(awards_of(db, guild, cycle, clan, now).await?.iter().map(super::Award::line).collect())
}

/// Ligne du journal du staff (mentions en texte, jamais pingées).
pub fn journal_line(user: &str, done: &Submitted) -> String {
    let cycle = server_label(&done.cycle.server_id, done.cycle.server_name.as_deref());
    let before = done.before.map(|years| format!(" (avant : {years})")).unwrap_or_default();
    format!("<@{user}> : {} ans de prison sur le cycle {cycle}{before}", done.years)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::cycle::service::{self as cycles, NewCycle, Opened, WipeSource};

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("stats-{}", uuid::Uuid::new_v4()));
        (crate::db::open_main(&dir.join("bot.db")).await.unwrap(), dir)
    }

    fn at(day: i8, hour: i8) -> DbTime {
        crate::util::time::utc(2026, 12, day, hour, 0, 0)
    }

    async fn open_cycle(db: &SqlitePool, guild: &str, server: &str, opened: DbTime) -> Cycle {
        let new = NewCycle {
            guild,
            server_id: server,
            server_name: None,
            opened_at: opened,
            wipe_at: crate::modules::cycle::wipe_after(opened),
            source: WipeSource::Computed,
            by: "lead",
        };
        match cycles::open(db, new, opened).await.unwrap() {
            Opened::New(cycle) | Opened::Already(cycle) => cycle,
        }
    }

    async fn session(db: &SqlitePool, guild: &str, user: &str, start: DbTime, end: Option<DbTime>, seen: DbTime) {
        sqlx::query(
            r#"INSERT INTO "PlaySession" ("guildId", "userId", "startedAt", "lastSeenAt", "endedAt") VALUES (?, ?, ?, ?, ?)"#,
        )
        .bind(guild)
        .bind(user)
        .bind(start)
        .bind(seen)
        .bind(end)
        .execute(db)
        .await
        .unwrap();
    }

    async fn op(
        db: &SqlitePool,
        guild: &str,
        id: &str,
        starts: DbTime,
        outcome: Option<&str>,
        answers: &[(&str, &str)],
    ) {
        sqlx::query(
            r#"INSERT INTO "Op" ("id", "guildId", "kind", "title", "startsAt", "createdById", "createdAt", "closedAt", "outcome")
               VALUES (?, ?, 'raid', 'Op', ?, 'lead', ?, ?, ?)"#,
        )
        .bind(id)
        .bind(guild)
        .bind(starts)
        .bind(starts)
        .bind(outcome.map(|_| starts))
        .bind(outcome)
        .execute(db)
        .await
        .unwrap();
        for (user, status) in answers {
            sqlx::query(
                r#"INSERT INTO "OpResponse" ("opId", "guildId", "userId", "status", "respondedAt") VALUES (?, ?, ?, ?, ?)"#,
            )
            .bind(id)
            .bind(guild)
            .bind(user)
            .bind(status)
            .bind(starts)
            .execute(db)
            .await
            .unwrap();
        }
    }

    async fn alert(
        db: &SqlitePool,
        guild: &str,
        id: &str,
        raised: DbTime,
        outcome: Option<&str>,
        arrivals: &[(&str, i64)],
    ) {
        sqlx::query(
            r#"INSERT INTO "RaidAlert" ("id", "guildId", "teamName", "baseLabel", "raisedById", "raisedAt", "closedAt", "outcome")
               VALUES (?, ?, 'Alpha', 'District 1', 'u9', ?, ?, ?)"#,
        )
        .bind(id)
        .bind(guild)
        .bind(raised)
        .bind(outcome.map(|_| raised))
        .bind(outcome)
        .execute(db)
        .await
        .unwrap();
        for (user, after) in arrivals {
            sqlx::query(
                r#"INSERT INTO "RaidResponder" ("alertId", "guildId", "userId", "respondedAt") VALUES (?, ?, ?, ?)"#,
            )
            .bind(id)
            .bind(guild)
            .bind(user)
            .bind(DbTime(raised.0 + jiff::SignedDuration::from_secs(*after)))
            .execute(db)
            .await
            .unwrap();
        }
    }

    fn period(from: DbTime, to: DbTime) -> Period {
        Period { from, to, cycle_id: None }
    }

    #[tokio::test]
    async fn playtime_is_cut_at_the_edges_of_the_period() {
        let (db, _dir) = temp_db().await;
        // 10 h → 14 h, dont 2 h dans la période qui commence à midi.
        session(&db, "g1", "u1", at(2, 10), Some(at(2, 14)), at(2, 14)).await;
        // Session en cours : compte jusqu'à la dernière fois vu en jeu.
        session(&db, "g1", "u1", at(2, 20), None, at(2, 21)).await;
        session(&db, "g2", "u1", at(2, 12), Some(at(2, 13)), at(2, 13)).await;
        let all = figures(&db, "g1", &period(at(2, 12), at(3, 0))).await.unwrap();
        assert_eq!(all["u1"].playtime, 3 * 3600);
        assert_eq!(all.len(), 1);
    }

    #[test]
    fn a_hidden_account_shows_its_steam_total_to_its_owner_only() {
        use crate::modules::steam::playtime::Reading;
        let reading = |total, private, hidden| Reading {
            total_minutes: total,
            recent_minutes: total,
            private,
            hidden,
            checked_at: at(1, 0),
        };
        assert_eq!(steam_total(&reading(Some(600), false, false), false), Some(600 * 60));
        assert_eq!(steam_total(&reading(Some(600), false, true), false), None, "masqué aux autres");
        assert_eq!(steam_total(&reading(Some(600), false, true), true), Some(600 * 60), "sa propre fiche");
        assert_eq!(steam_total(&reading(None, true, false), true), None, "détails de jeu privés");
    }

    #[tokio::test]
    async fn the_steam_total_is_the_last_readable_reading_whatever_the_period() {
        use crate::modules::steam::{api::Owned, playtime, service as steam};
        let (db, _dir) = temp_db().await;
        for (guild, user, steam_id) in [
            ("g1", "u1", "76561198000000001"),
            ("g1", "prive", "76561198000000002"),
            ("g1", "masque", "76561198000000003"),
            ("g2", "u1", "76561198000000001"),
        ] {
            let new = steam::NewLink { guild, user, steam_id, verified: true, by: user };
            steam::link(&db, new).await.unwrap();
        }
        let played = |total_minutes| Owned::Played { total_minutes, recent_minutes: 30 };
        playtime::record(&db, "g1", "u1", "76561198000000001", played(600), at(1, 0)).await.unwrap();
        playtime::record(&db, "g1", "prive", "76561198000000002", Owned::Private, at(1, 0)).await.unwrap();
        playtime::record(&db, "g1", "masque", "76561198000000003", played(900), at(1, 0)).await.unwrap();
        playtime::record(&db, "g2", "u1", "76561198000000001", played(9000), at(1, 0)).await.unwrap();
        steam::set_hidden(&db, "g1", "masque", true).await.unwrap();

        // Une période sans aucune session : le relevé Steam compte quand même.
        let all = figures(&db, "g1", &period(at(5, 0), at(6, 0))).await.unwrap();
        assert_eq!(all["u1"].steam_total, Some(600 * 60), "borné au serveur");
        assert_eq!(all["u1"].playtime, 0);
        assert!(!all.contains_key("prive"), "détails de jeu privés : rien à classer");
        assert!(!all.contains_key("masque"), "compte masqué aux autres membres : pas classé");
    }

    #[tokio::test]
    async fn attendance_counts_present_and_late_on_closed_ops_only() {
        let (db, _dir) = temp_db().await;
        let answers = [("u1", "PRESENT"), ("u2", "RETARD"), ("u3", "ABSENT")];
        op(&db, "g1", "o1", at(2, 20), Some("REUSSIE"), &answers).await;
        op(&db, "g1", "o2", at(3, 20), Some("ECHOUEE"), &[("u1", "PRESENT")]).await;
        op(&db, "g1", "o3", at(3, 21), Some("ANNULEE"), &[("u1", "PRESENT")]).await;
        op(&db, "g1", "o4", at(3, 22), None, &[("u1", "PRESENT")]).await;
        op(&db, "g1", "o5", at(9, 20), Some("REUSSIE"), &[("u1", "PRESENT")]).await;
        op(&db, "g2", "o6", at(2, 20), Some("REUSSIE"), &[("u1", "PRESENT")]).await;
        let all = figures(&db, "g1", &period(at(1, 0), at(8, 0))).await.unwrap();
        assert_eq!((all["u1"].ops_attended, all["u2"].ops_attended), (2, 1));
        assert!(!all.contains_key("u3"), "une absence ne compte pas");
        let results = collective(&db, "g1", &period(at(1, 0), at(8, 0))).await.unwrap();
        assert_eq!((results.ops_won, results.ops_lost), (1, 1));
    }

    #[tokio::test]
    async fn defenses_and_response_times_come_from_real_alerts() {
        let (db, _dir) = temp_db().await;
        alert(&db, "g1", "a1", at(2, 20), Some("REPOUSSE"), &[("u1", 30), ("u2", 90)]).await;
        alert(&db, "g1", "a2", at(3, 20), Some("RAIDEE"), &[("u1", 50)]).await;
        alert(&db, "g1", "a3", at(3, 21), None, &[("u1", 10)]).await;
        alert(&db, "g1", "a4", at(4, 20), Some("FAUSSE_ALERTE"), &[("u1", 1)]).await;
        alert(&db, "g2", "a5", at(2, 20), Some("REPOUSSE"), &[("u1", 1)]).await;
        let all = figures(&db, "g1", &period(at(1, 0), at(8, 0))).await.unwrap();
        assert_eq!(all["u1"].responses, [30, 50, 10], "la fausse alerte ne compte pas");
        assert_eq!(all["u2"].responses, [90]);
        let results = collective(&db, "g1", &period(at(1, 0), at(8, 0))).await.unwrap();
        assert_eq!((results.alerts_repelled, results.alerts_raided, results.false_alarms), (1, 1, 1));
    }

    #[tokio::test]
    async fn jail_years_are_declared_per_cycle_and_summed_for_all_time() {
        let (db, _dir) = temp_db().await;
        let first = open_cycle(&db, "g1", "EU-0 1810", at(1, 18)).await;
        let second = open_cycle(&db, "g1", "EU-0 1811", at(2, 18)).await;
        let foreign = open_cycle(&db, "g2", "EU-0 1810", at(1, 18)).await;
        let declare_for = |cycle: &str, user: &'static str, years: i64| {
            let cycle = cycle.to_owned();
            let db = db.clone();
            async move {
                let new = Declaration { guild: "g1", cycle_id: &cycle, user, years, by: user };
                declare(&db, new, at(8, 0)).await.unwrap()
            }
        };
        assert_eq!(declare_for(&first.id, "u1", 30).await, None);
        assert_eq!(declare_for(&first.id, "u1", 40).await, Some(30), "une déclaration remplace l'autre");
        declare_for(&second.id, "u1", 10).await;
        declare_for(&second.id, "u2", 5).await;
        // Un cycle d'un autre serveur n'accepte rien.
        declare_for(&foreign.id, "u3", 5).await;
        assert_eq!(declared(&db, "g2", &foreign.id, "u3").await.unwrap(), None);

        let cycle = figures(&db, "g1", &Period::cycle(&first, at(8, 0))).await.unwrap();
        assert_eq!(cycle["u1"].jail_years, 40);
        assert!(!cycle.contains_key("u2"));
        let ever = figures(&db, "g1", &Period::all_time(at(9, 0))).await.unwrap();
        assert_eq!((ever["u1"].jail_years, ever["u2"].jail_years), (50, 5));

        assert_eq!(declare_for(&second.id, "u2", 0).await, Some(5), "0 an efface");
        assert_eq!(declared(&db, "g1", &second.id, "u2").await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_submission_checks_the_years_the_cycle_and_the_delay() {
        let (db, _dir) = temp_db().await;
        let mine = open_cycle(&db, "g1", "EU-0 1810", at(1, 18)).await;
        let foreign = open_cycle(&db, "g2", "EU-0 1810", at(1, 18)).await;
        fn ask(cycle_id: &str, years: i64, manager: bool) -> Submission<'_> {
            Submission { guild: "g1", cycle_id, user: "u1", years, by: "u1", manager }
        }
        let (mine_id, foreign_id) = (mine.id.as_str(), foreign.id.as_str());
        assert!(submit(&db, ask(mine_id, 41, false), at(3, 0)).await.unwrap().is_err());
        assert_eq!(submit(&db, ask(foreign_id, 10, false), at(3, 0)).await.unwrap(), Err(NO_CYCLE.to_owned()));
        let done = submit(&db, ask(mine_id, 25, false), at(3, 0)).await.unwrap().unwrap();
        assert_eq!((done.before, done.years), (None, 25));
        assert_eq!(journal_line("u1", &done), "<@u1> : 25 ans de prison sur le cycle EU-0 1810");

        cycles::close(&db, "g1", &mine.id, at(8, 18)).await.unwrap();
        let ids = |cycles: Vec<Cycle>| cycles.into_iter().map(|c| c.id).collect::<Vec<_>>();
        assert_eq!(ids(declarable(&db, "g1", at(9, 0)).await.unwrap()), std::slice::from_ref(&mine.id));
        // Le cycle suivant ouvre : celui qui vient de finir reste déclarable, en second.
        let next = open_cycle(&db, "g1", "EU-0 1811", at(8, 19)).await;
        assert_eq!(ids(declarable(&db, "g1", at(9, 0)).await.unwrap()), [next.id.clone(), mine.id.clone()]);
        assert!(submit(&db, ask(mine_id, 30, false), at(11, 0)).await.unwrap().is_err(), "clos depuis plus de 48 h");
        assert_eq!(ids(declarable(&db, "g1", at(11, 0)).await.unwrap()), std::slice::from_ref(&next.id));
        let fixed = submit(&db, ask(mine_id, 30, true), at(11, 0)).await.unwrap().unwrap();
        assert_eq!(fixed.before, Some(25), "le staff corrige");
    }

    #[tokio::test]
    async fn cycles_are_listed_running_first_then_the_last_closed() {
        let (db, _dir) = temp_db().await;
        let old = open_cycle(&db, "g1", "EU-0 1", at(1, 0)).await;
        cycles::close(&db, "g1", &old.id, at(2, 0)).await.unwrap();
        let running = open_cycle(&db, "g1", "EU-0 2", at(3, 0)).await;
        open_cycle(&db, "g2", "EU-0 3", at(3, 0)).await;
        let listed: Vec<String> = cycles(&db, "g1", 10).await.unwrap().into_iter().map(|c| c.id).collect();
        assert_eq!(listed, [running.id.clone(), old.id.clone()]);
        assert!(cycle(&db, "g2", &running.id).await.unwrap().is_none());
    }
}
