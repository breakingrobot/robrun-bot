//! Départ d'un membre du serveur Discord : ses données personnelles de ce
//! serveur sont effacées.
//!
//! Liaison Steam, présence, sessions de jeu, temps total relevé sur Steam, accueil, alertes, vote, créneau,
//! réponses aux ops, absences, années de prison déclarées, acceptation du règlement, réglages de notifications,
//! places en équipe et en réserve des cycles en cours, places et abonnements de la recherche de mates partent ensemble, en
//! une transaction ; ses recherches de mates ouvertes sont closes d'office. Le journal du staff reste tel
//! quel, ainsi que la composition des cycles archivés. La simple perte du rôle Soldat n'efface rien.

use crate::context::Ctx;
use crate::modules::equipes::{
    salons,
    service::{self as equipes, Left, Team},
};
use anyhow::Result;
use sqlx::SqlitePool;
use std::collections::HashSet;
use twilight_model::id::{
    Id,
    marker::{GuildMarker, UserMarker},
};

/// Tables où une ligne appartient à un membre (`"guildId"`, `"userId"`).
const PERSONAL: &[&str] = &[
    "SteamLink",
    "SteamPresence",
    "PlaySession",
    "SteamWelcome",
    "SteamWatch",
    "SteamPlaytime",
    "CycleVote",
    "MemberSlot",
    "OpResponse",
    "OpAbsence",
    "RaidResponder",
    "CibleVote",
    "Timer",
    "TimerUpgrade",
    "MatesMember",
    "MatesSubscription",
    "NotificationChoice",
    "NotificationQuiet",
    "BonPlanVote",
    "JailDeclaration",
    "InfoAcceptance",
];

/// Équipes touchées par un effacement : leurs salons et les panneaux suivent.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Erased {
    /// Équipes restantes dont le membre est parti (vocal et fil à resynchroniser).
    pub teams: Vec<String>,
    /// Équipes dont il était le dernier membre, supprimées : salons à retirer.
    pub disbanded: Vec<Team>,
    /// Cibles qui perdent son vote d'intérêt : fiches, panneau et site à rafraîchir.
    pub cibles: Vec<String>,
}

/// Efface en une transaction les données personnelles de `user` sur `guild`.
/// Le capitaine qui part laisse sa place selon les règles de `equipes::leave`.
pub async fn erase(db: &SqlitePool, guild: &str, user: &str) -> Result<Erased> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let teams: Vec<(String,)> = sqlx::query_as(
        r#"SELECT t."id" FROM "TeamMember" m
           JOIN "Team" t ON t."id" = m."teamId"
           JOIN "Cycle" c ON c."id" = t."cycleId" AND c."guildId" = t."guildId"
           WHERE t."guildId" = ? AND m."userId" = ? AND c."closedAt" IS NULL
           ORDER BY t."createdAt", t."id""#,
    )
    .bind(guild)
    .bind(user)
    .fetch_all(&mut *tx)
    .await?;
    let mut erased = Erased::default();
    for (team_id,) in teams {
        match equipes::leave_in(&mut tx, guild, &team_id, user).await? {
            Left::NotMember => {}
            Left::Disbanded(team) => erased.disbanded.push(team),
            Left::Removed | Left::CaptainNow(_) => erased.teams.push(team_id),
        }
    }
    sqlx::query(
        r#"DELETE FROM "TeamReserve" WHERE "userId" = ?
           AND "cycleId" IN (SELECT "id" FROM "Cycle" WHERE "guildId" = ? AND "closedAt" IS NULL)"#,
    )
    .bind(user)
    .bind(guild)
    .execute(&mut *tx)
    .await?;
    let cibles: Vec<(String,)> =
        sqlx::query_as(r#"SELECT "cibleId" FROM "CibleVote" WHERE "guildId" = ? AND "userId" = ? ORDER BY "cibleId""#)
            .bind(guild)
            .bind(user)
            .fetch_all(&mut *tx)
            .await?;
    erased.cibles = cibles.into_iter().map(|(id,)| id).collect();
    for table in PERSONAL {
        sqlx::query(sqlx::AssertSqlSafe(format!(r#"DELETE FROM "{table}" WHERE "guildId" = ? AND "userId" = ?"#)))
            .bind(guild)
            .bind(user)
            .execute(&mut *tx)
            .await?;
    }
    // Ses recherches de mates encore ouvertes sont closes d'office : les autres membres sont libérés.
    sqlx::query(
        r#"UPDATE "MatesSearch" SET "closedAt" = ? WHERE "guildId" = ? AND "hostId" = ? AND "closedAt" IS NULL"#,
    )
    .bind(crate::util::time::DbTime::now())
    .bind(guild)
    .bind(user)
    .execute(&mut *tx)
    .await?;
    sqlx::query(r#"DELETE FROM "SteamWatchNotice" WHERE "guildId" = ? AND ("watcherId" = ? OR "userId" = ?)"#)
        .bind(guild)
        .bind(user)
        .bind(user)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(erased)
}

/// Événement `MemberRemove` : efface puis remet à jour salons d'équipe,
/// panneaux et site en direct. Les erreurs sont tracées.
pub async fn on_member_remove(ctx: &Ctx, guild_id: Id<GuildMarker>, user_id: Id<UserMarker>) {
    if ctx.cache.current_user().is_some_and(|me| me.id == user_id) {
        return;
    }
    let guild = guild_id.to_string();
    let erased = match erase(&ctx.db, &guild, &user_id.to_string()).await {
        Ok(erased) => erased,
        Err(error) => {
            tracing::error!(?error, %guild, "départ d'un membre : effacement impossible");
            return;
        }
    };
    for team in &erased.teams {
        salons::sync(ctx, &guild, team).await;
    }
    for team in &erased.disbanded {
        salons::drop_channels(ctx, team).await;
    }
    if !erased.cibles.is_empty() {
        crate::modules::cibles::publish::refresh_many(ctx, &guild, &erased.cibles).await;
    }
    crate::modules::panneaux::clan_changed(ctx, &guild).await;
    // Départ du serveur : il sort tout de suite des classements du panneau.
    crate::modules::stats::panel::request(&guild);
    crate::modules::mates::publish::refresh_all(ctx, &guild).await;
    // Ses votes partent : classement du panneau et site à jour.
    crate::modules::bonsplans::publish::refresh(ctx, &guild).await;
    // Son acceptation du règlement part : liste du site à jour.
    ctx.events.publish(&guild, crate::events::Topic::Infos);
}

/// Membres qui ont des données personnelles sur `guild` (liaison, vote,
/// créneau, abonnement, réponse à une op, absence, « J'arrive » sur une
/// alerte raid, place ou abonnement de la recherche de mates, place en équipe ou en
/// réserve d'un cycle en cours, vote d'intérêt sur une cible, années de prison déclarées, acceptation du
/// règlement).
pub async fn traced_users(db: &SqlitePool, guild: &str) -> Result<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"SELECT "userId" FROM "SteamLink" WHERE "guildId" = ?1
           UNION SELECT "userId" FROM "CycleVote" WHERE "guildId" = ?1
           UNION SELECT "userId" FROM "MemberSlot" WHERE "guildId" = ?1
           UNION SELECT "userId" FROM "SteamWatch" WHERE "guildId" = ?1
           UNION SELECT "userId" FROM "OpResponse" WHERE "guildId" = ?1
           UNION SELECT "userId" FROM "OpAbsence" WHERE "guildId" = ?1
           UNION SELECT "userId" FROM "RaidResponder" WHERE "guildId" = ?1
           UNION SELECT "userId" FROM "Timer" WHERE "guildId" = ?1
           UNION SELECT "userId" FROM "TimerUpgrade" WHERE "guildId" = ?1
           UNION SELECT "userId" FROM "MatesMember" WHERE "guildId" = ?1
           UNION SELECT "userId" FROM "MatesSubscription" WHERE "guildId" = ?1
           UNION SELECT "userId" FROM "NotificationChoice" WHERE "guildId" = ?1
           UNION SELECT "userId" FROM "NotificationQuiet" WHERE "guildId" = ?1
           UNION SELECT "userId" FROM "BonPlanVote" WHERE "guildId" = ?1
           UNION SELECT "userId" FROM "JailDeclaration" WHERE "guildId" = ?1
           UNION SELECT m."userId" FROM "TeamMember" m JOIN "Cycle" c ON c."id" = m."cycleId"
                 WHERE c."guildId" = ?1 AND c."closedAt" IS NULL
           UNION SELECT r."userId" FROM "TeamReserve" r JOIN "Cycle" c ON c."id" = r."cycleId"
                 WHERE c."guildId" = ?1 AND c."closedAt" IS NULL
           UNION SELECT "userId" FROM "CibleVote" WHERE "guildId" = ?1
           UNION SELECT "userId" FROM "InfoAcceptance" WHERE "guildId" = ?1
           ORDER BY 1"#,
    )
    .bind(guild)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(user,)| user).collect())
}

/// Départs manqués (bot arrêté pendant le départ) : les membres tracés absents
/// du serveur. Rien tant que la liste des membres reçue n'est pas complète,
/// pour ne jamais effacer quelqu'un d'encore présent.
pub fn missed_departures(traced: Vec<String>, present: &HashSet<String>, complete: bool) -> Vec<String> {
    if !complete {
        return Vec::new();
    }
    traced.into_iter().filter(|user| !present.contains(user)).collect()
}

/// Intervalle du rattrapage des départs manqués.
const CATCH_UP_EVERY: std::time::Duration = std::time::Duration::from_secs(600);

/// Rattrapage périodique des départs manqués, sur chaque serveur dont le
/// cache des membres est complet.
pub fn spawn_catch_up(ctx: crate::context::Context) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(CATCH_UP_EVERY);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            let guilds: Vec<Id<GuildMarker>> =
                ctx.cache.iter().guilds().map(|g| g.id()).filter(|id| ctx.config.is_guild_allowed(*id)).collect();
            for guild_id in guilds {
                if let Err(error) = catch_up(&ctx, guild_id).await {
                    tracing::warn!(?error, %guild_id, "rattrapage des départs");
                }
            }
        }
    });
}

async fn catch_up(ctx: &Ctx, guild_id: Id<GuildMarker>) -> Result<()> {
    let Some(present) =
        ctx.cache.guild_members(guild_id).map(|ids| ids.iter().map(ToString::to_string).collect::<HashSet<_>>())
    else {
        return Ok(());
    };
    let expected = ctx.cache.guild(guild_id).and_then(|g| g.member_count());
    let complete = expected.is_some_and(|count| count == present.len() as u64);
    let traced = traced_users(&ctx.db, &guild_id.to_string()).await?;
    for user in missed_departures(traced, &present, complete) {
        let Ok(user_id) = user.parse::<Id<UserMarker>>() else { continue };
        tracing::info!(%guild_id, %user_id, "départ manqué : données effacées");
        on_member_remove(ctx, guild_id, user_id).await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::bonsplans::service as bonsplans;
    use crate::modules::cibles::service as cibles;
    use crate::modules::cycle::service::{self as cycles, NewCycle, Opened, WipeSource};
    use crate::modules::equipes::service::{NewTeam, Role};
    use crate::modules::notifications::service as notifications;
    use crate::modules::ops::service as ops;
    use crate::modules::raid::service as raid;
    use crate::modules::stats::service as stats;
    use crate::modules::steam::{State, service as steam, store};
    use crate::util::time::DbTime;

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("depart-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    fn at(day: i8, hour: i8) -> DbTime {
        crate::util::time::utc(2026, 12, day, hour, 0, 0)
    }

    /// District « Fall Rock T2 » du serveur.
    async fn rock(db: &SqlitePool, guild: &str) -> crate::modules::raid::districts::Named {
        let input = crate::modules::raid::districts::Input { name: "Fall Rock".to_owned(), tier: Some(2) };
        crate::modules::raid::districts::service::resolve(db, guild, &input, "lead", at(2, 9)).await.unwrap().unwrap()
    }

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

    async fn team(db: &SqlitePool, guild: &str, cycle_id: &str, name: &str, captain: &str) -> Team {
        let new = NewTeam { guild, cycle_id, name, color: None, captain };
        match equipes::create(db, new, at(2, 9)).await.unwrap() {
            equipes::Created::Team(team) => team,
            other => panic!("équipe non créée : {other:?}"),
        }
    }

    async fn count(db: &SqlitePool, sql: impl sqlx::SqlSafeStr, guild: &str, user: &str) -> i64 {
        let (n,): (i64,) = sqlx::query_as(sql).bind(guild).bind(user).fetch_one(db).await.unwrap();
        n
    }

    /// Lignes restantes de `user` sur `guild`, toutes tables personnelles confondues.
    async fn traces(db: &SqlitePool, guild: &str, user: &str) -> i64 {
        let mut total = 0;
        for table in PERSONAL {
            let sql = format!(r#"SELECT COUNT(*) FROM "{table}" WHERE "guildId" = ? AND "userId" = ?"#);
            total += count(db, sqlx::AssertSqlSafe(sql), guild, user).await;
        }
        total += count(
            db,
            r#"SELECT COUNT(*) FROM "SteamWatchNotice" WHERE "guildId" = ?1 AND ("watcherId" = ?2 OR "userId" = ?2)"#,
            guild,
            user,
        )
        .await;
        total
    }

    /// Donne à `user` une trace dans chaque table personnelle de `guild`.
    async fn fill(db: &SqlitePool, guild: &str, user: &str, steam_id: &str) {
        let link = steam::NewLink { guild, user, steam_id, verified: true, by: user };
        assert_eq!(steam::link(db, link).await.unwrap(), steam::LinkOutcome::Linked);
        steam::observe(db, guild, user, &State::InGame, at(2, 20)).await.unwrap();
        let played = crate::modules::steam::api::Owned::Played { total_minutes: 600, recent_minutes: 60 };
        assert!(crate::modules::steam::playtime::record(db, guild, user, steam_id, played, at(2, 20)).await.unwrap());
        store::record_welcome(db, guild, user, at(2, 8)).await.unwrap();
        store::set_watch(db, guild, user, true).await.unwrap();
        store::record_watch_notice(db, guild, user, "autre", at(2, 21)).await.unwrap();
        store::record_watch_notice(db, guild, "autre", user, at(2, 21)).await.unwrap();
        assert!(equipes::set_slot(db, guild, user, "21 h - 1 h").await.unwrap());
        let proposal = cycles::propose(db, guild, "EU-0 2000", None, user, at(2, 10)).await.unwrap();
        assert!(cycles::vote(db, guild, user, &proposal).await.unwrap());
        let new_op = ops::NewOp {
            guild,
            cycle_id: None,
            kind: crate::modules::ops::Kind::Raid,
            title: "Raid",
            size: None,
            starts_at: at(3, 20),
            by: "lead",
        };
        let op = ops::create(db, new_op, at(2, 11)).await.unwrap();
        ops::respond(db, guild, &op.id, user, crate::modules::ops::Status::Present, at(2, 12)).await.unwrap();
        let day = jiff::civil::date(2026, 12, 20);
        ops::add_absence(db, guild, user, day, day, None, at(2, 12)).await.unwrap();
        let cycle_id = cycle(db, guild, "EU-0 1810").await;
        let details = crate::modules::cibles::Details {
            name: "Entrepôt".to_owned(),
            district: None,
            colony: 12,
            clan: None,
            notes: None,
        };
        let rock = rock(db, guild).await;
        let new = cibles::NewCible {
            guild,
            cycle_id: &cycle_id,
            details: &details,
            district: &rock,
            captures: &[],
            by: "lead",
        };
        let cible = cibles::create(db, new, at(2, 13)).await.unwrap();
        cibles::vote(db, guild, &cible.id, user, at(2, 13)).await.unwrap();
        // Minuteur et améliorations mémorisées.
        use crate::modules::minuteurs::{Kind, Upgrades, service as minuteurs};
        let timer = minuteurs::NewTimer {
            kind: Kind::Labo,
            name: "Labo".to_owned(),
            duration: jiff::SignedDuration::from_mins(60),
            custom: false,
        };
        minuteurs::insert(db, guild, user, &timer, at(2, 13)).await.unwrap();
        minuteurs::save_upgrades(db, guild, user, &Upgrades { fan: true, ..Upgrades::default() }, at(2, 13))
            .await
            .unwrap();
        // Recherche de mates lancée (place prise) et abonnement à une activité.
        let search = crate::modules::mates::parse_search("braquage", None, None).unwrap();
        crate::modules::mates::service::launch(db, guild, &search, user, at(2, 13)).await.unwrap();
        crate::modules::mates::service::toggle_subscription(db, guild, user, "cargo", at(2, 13)).await.unwrap();
        let (raid, quiet) =
            (crate::modules::notifications::Kind::RaidAlert, crate::modules::notifications::QuietHours::new(0, 60));
        notifications::set_choice(db, guild, user, raid, Some(crate::modules::notifications::Delivery::Off), at(2, 12))
            .await
            .unwrap();
        notifications::set_quiet(db, guild, user, quiet, at(2, 12)).await.unwrap();
        let draft = crate::modules::bonsplans::parse_draft("Revente", "Le port rachète plus cher.", "argent", None);
        let plan = bonsplans::create(db, guild, &draft.unwrap(), "autre", at(2, 13)).await.unwrap();
        assert!(bonsplans::toggle_vote(db, guild, &plan.id, user, at(2, 14)).await.unwrap());
        let cycle_id = cycle(db, guild, "EU-0 3000").await;
        let declaration = stats::Declaration { guild, cycle_id: &cycle_id, user, years: 12, by: user };
        stats::declare(db, declaration, at(8, 18)).await.unwrap();
        crate::modules::infos::service::accept(db, guild, user, at(2, 15)).await.unwrap();
    }

    #[tokio::test]
    async fn the_searches_of_a_departing_host_are_closed() {
        use crate::modules::mates::{parse_search, service as mates};
        let (db, dir) = temp_db().await;
        let new = parse_search("braquage", None, None).unwrap();
        let mates::Launched::New(search) = mates::launch(&db, "g1", &new, "host", at(2, 13)).await.unwrap() else {
            panic!("recherche")
        };
        mates::join(&db, "g1", &search.id, "u2", at(2, 14)).await.unwrap();
        erase(&db, "g1", "host").await.unwrap();
        let closed = mates::get(&db, "g1", &search.id).await.unwrap().unwrap();
        assert!(closed.closed_at.is_some() && closed.closed_by.is_none(), "close d'office");
        assert_eq!(mates::open_search_of(&db, "g1", "u2").await.unwrap(), None, "u2 est libre");
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn leaving_the_server_erases_personal_data_of_that_server_only() {
        let (db, dir) = temp_db().await;
        fill(&db, "g1", "u1", "76561190000000001").await;
        fill(&db, "g2", "u1", "76561190000000001").await;
        fill(&db, "g1", "u2", "76561190000000002").await;
        assert!(traces(&db, "g1", "u1").await > PERSONAL.len() as i64);
        let (elsewhere, neighbour) = (traces(&db, "g2", "u1").await, traces(&db, "g1", "u2").await);

        let erased = erase(&db, "g1", "u1").await.unwrap();
        assert_eq!((erased.teams.len(), erased.disbanded.len(), erased.cibles.len()), (0, 0, 1));

        assert_eq!(traces(&db, "g1", "u1").await, 0);
        let jail = r#"SELECT COUNT(*) FROM "JailDeclaration" WHERE "guildId" = ? AND "userId" = ?"#;
        assert_eq!(count(&db, jail, "g1", "u1").await, 0, "années de prison déclarées");
        let steam_total = r#"SELECT COUNT(*) FROM "SteamPlaytime" WHERE "guildId" = ? AND "userId" = ?"#;
        assert_eq!(count(&db, steam_total, "g1", "u1").await, 0, "temps total relevé sur Steam");
        assert_eq!(count(&db, steam_total, "g2", "u1").await, 1, "gardé sur l'autre serveur");
        let rules = r#"SELECT COUNT(*) FROM "InfoAcceptance" WHERE "guildId" = ? AND "userId" = ?"#;
        assert_eq!(count(&db, rules, "g1", "u1").await, 0, "acceptation du règlement");
        assert_eq!(count(&db, rules, "g1", "u2").await, 1);
        // Le même membre ailleurs et les autres membres d'ici gardent tout.
        assert_eq!(traces(&db, "g2", "u1").await, elsewhere);
        assert_eq!(traces(&db, "g1", "u2").await, neighbour);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_departure_names_the_targets_that_lose_an_interest() {
        let (db, dir) = temp_db().await;
        let cycle_id = cycle(&db, "g1", "EU-0 1810").await;
        let mut spotted = Vec::new();
        for name in ["Entrepôt", "Silo", "Tour"] {
            let details = crate::modules::cibles::Details {
                name: name.to_owned(),
                district: None,
                colony: 12,
                clan: None,
                notes: None,
            };
            let rock = rock(&db, "g1").await;
            let new = cibles::NewCible {
                guild: "g1",
                cycle_id: &cycle_id,
                details: &details,
                district: &rock,
                captures: &[],
                by: "lead",
            };
            spotted.push(cibles::create(&db, new, at(2, 13)).await.unwrap().id);
        }
        cibles::vote(&db, "g1", &spotted[0], "u1", at(2, 14)).await.unwrap();
        cibles::vote(&db, "g1", &spotted[2], "u1", at(2, 14)).await.unwrap();
        cibles::vote(&db, "g1", &spotted[1], "u2", at(2, 14)).await.unwrap();

        let erased = erase(&db, "g1", "u1").await.unwrap();

        let mut expected = vec![spotted[0].clone(), spotted[2].clone()];
        expected.sort();
        assert_eq!(erased.cibles, expected, "fiches et panneau à rafraîchir");
        assert_eq!(cibles::voters(&db, "g1", &spotted[0]).await.unwrap(), Vec::<String>::new());
        assert_eq!(cibles::voters(&db, "g1", &spotted[1]).await.unwrap(), ["u2"]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn the_captain_who_leaves_hands_over_and_a_lone_member_disbands_his_team() {
        let (db, dir) = temp_db().await;
        let c = cycle(&db, "g1", "EU-0 1810").await;
        let alpha = team(&db, "g1", &c, "Alpha", "u1").await;
        equipes::join(&db, "g1", &alpha.id, "u2", Role::Remplacant, at(2, 10)).await.unwrap();
        equipes::join(&db, "g1", &alpha.id, "u3", Role::Titulaire, at(2, 11)).await.unwrap();
        let solo = team(&db, "g1", &c, "Solo", "u9").await;
        equipes::join(&db, "g1", &solo.id, "u1", Role::Remplacant, at(2, 12)).await.unwrap();
        let other = team(&db, "g1", &cycle(&db, "g1", "EU-0 1900").await, "Seul", "u1").await;
        // Sans équipe sur un troisième serveur de jeu : en réserve.
        let spare = cycle(&db, "g1", "EU-0 2100").await;
        assert!(equipes::reserve_join(&db, "g1", &spare, "u1", at(2, 13)).await.unwrap());

        let erased = erase(&db, "g1", "u1").await.unwrap();

        // Le plus ancien titulaire prend la suite, même arrivé après un remplaçant.
        let alpha_now = equipes::team(&db, "g1", &alpha.id).await.unwrap().unwrap();
        assert_eq!(alpha_now.captain_id, "u3");
        assert!(alpha_now.members.iter().all(|m| m.user_id != "u1"));
        let mut followed = erased.teams.clone();
        followed.sort();
        let mut expected = vec![alpha.id.clone(), solo.id.clone()];
        expected.sort();
        assert_eq!(followed, expected);
        assert_eq!(erased.disbanded.iter().map(|t| t.id.clone()).collect::<Vec<_>>(), vec![other.id.clone()]);
        assert!(equipes::team(&db, "g1", &other.id).await.unwrap().is_none());
        assert!(equipes::reserve(&db, "g1", &spare).await.unwrap().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_steam_poll_finishing_after_the_departure_writes_nothing_back() {
        let (db, dir) = temp_db().await;
        fill(&db, "g1", "u1", "76561190000000001").await;
        // La relève a lu la liste des comptes liés avant le départ, et écrit après.
        erase(&db, "g1", "u1").await.unwrap();
        let change = steam::observe(&db, "g1", "u1", &State::InGame, at(3, 20)).await.unwrap();
        assert_eq!(change, steam::Change::default());
        assert_eq!(traces(&db, "g1", "u1").await, 0);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn missed_departures_are_caught_up_only_with_a_complete_member_list() {
        let (db, dir) = temp_db().await;
        fill(&db, "g1", "u1", "76561190000000001").await;
        fill(&db, "g1", "u2", "76561190000000002").await;
        let c = cycle(&db, "g1", "EU-0 1810").await;
        let alpha = team(&db, "g1", &c, "Alpha", "u3").await;
        fill(&db, "g2", "u4", "76561190000000004").await;
        // Un « J'arrive » sur une alerte raid suffit à être suivi.
        let rock = rock(&db, "g1").await;
        let base = raid::save_base(&db, "g1", &alpha.id, (&rock, 1), "u3", at(2, 10)).await.unwrap().unwrap();
        let raid::Raised::New(alert) = raid::raise(&db, "g1", &base, "u3", at(2, 10)).await.unwrap() else {
            panic!("alerte")
        };
        raid::respond(&db, "g1", &alert.id, "u7", at(2, 10)).await.unwrap();
        // Un vote pour un bon plan aussi.
        let draft = crate::modules::bonsplans::parse_draft("Revente", "Le port rachète plus cher.", "argent", None);
        let plan = bonsplans::create(&db, "g1", &draft.unwrap(), "u3", at(2, 10)).await.unwrap();
        bonsplans::toggle_vote(&db, "g1", &plan.id, "u8", at(2, 10)).await.unwrap();
        // Une réponse à une op ou une absence suffit à être suivi.
        let op = ops::create(
            &db,
            ops::NewOp {
                guild: "g1",
                cycle_id: None,
                kind: crate::modules::ops::Kind::Raid,
                title: "Raid",
                size: None,
                starts_at: at(3, 20),
                by: "lead",
            },
            at(2, 11),
        )
        .await
        .unwrap();
        ops::respond(&db, "g1", &op.id, "u5", crate::modules::ops::Status::Absent, at(2, 12)).await.unwrap();
        let day = jiff::civil::date(2026, 12, 20);
        ops::add_absence(&db, "g1", "u6", day, day, None, at(2, 12)).await.unwrap();
        // Une acceptation du règlement (notée tant qu'il était membre) s'efface aussi.
        crate::modules::infos::service::accept(&db, "g1", "u9", at(2, 12)).await.unwrap();
        let traced = traced_users(&db, "g1").await.unwrap();
        assert_eq!(traced, ["u1", "u2", "u3", "u5", "u6", "u7", "u8", "u9"]);

        let present = HashSet::from(["u2".to_owned()]);
        assert_eq!(missed_departures(traced.clone(), &present, true), ["u1", "u3", "u5", "u6", "u7", "u8", "u9"]);
        // Liste des membres encore en chargement : personne n'est effacé.
        assert!(missed_departures(traced, &present, false).is_empty());
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn archived_cycles_keep_their_composition() {
        let (db, dir) = temp_db().await;
        let c = cycle(&db, "g1", "EU-0 1810").await;
        let alpha = team(&db, "g1", &c, "Alpha", "u1").await;
        equipes::join(&db, "g1", &alpha.id, "u2", Role::Titulaire, at(2, 10)).await.unwrap();
        assert!(cycles::close(&db, "g1", &c, at(8, 18)).await.unwrap());

        assert_eq!(erase(&db, "g1", "u1").await.unwrap(), Erased::default());

        let archived = equipes::team(&db, "g1", &alpha.id).await.unwrap().unwrap();
        assert_eq!(archived.captain_id, "u1");
        assert_eq!(archived.members.len(), 2);
        std::fs::remove_dir_all(dir).ok();
    }
}
