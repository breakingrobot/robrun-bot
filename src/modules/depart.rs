//! Départ d'un membre du serveur Discord : ses données personnelles de ce
//! serveur sont effacées.
//!
//! Liaison Steam, présence, sessions de jeu, accueil, alertes, vote, créneau,
//! places en équipe et en réserve des cycles en cours partent ensemble, en une
//! transaction. Le journal du staff reste tel quel, ainsi que la composition
//! des cycles archivés. La simple perte du rôle Soldat n'efface rien.

use crate::context::Ctx;
use crate::modules::equipes::{
    salons,
    service::{self as equipes, Left, Team},
};
use anyhow::Result;
use sqlx::SqlitePool;
use twilight_model::id::{
    Id,
    marker::{GuildMarker, UserMarker},
};

/// Tables où une ligne appartient à un membre (`"guildId"`, `"userId"`).
const PERSONAL: &[&str] =
    &["SteamLink", "SteamPresence", "PlaySession", "SteamWelcome", "SteamWatch", "CycleVote", "MemberSlot"];

/// Équipes touchées par un effacement : leurs salons et les panneaux suivent.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Erased {
    /// Équipes restantes dont le membre est parti (vocal et fil à resynchroniser).
    pub teams: Vec<String>,
    /// Équipes dont il était le dernier membre, supprimées : salons à retirer.
    pub disbanded: Vec<Team>,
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
            Left::Left | Left::CaptainNow(_) => erased.teams.push(team_id),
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
    for table in PERSONAL {
        sqlx::query(&format!(r#"DELETE FROM "{table}" WHERE "guildId" = ? AND "userId" = ?"#))
            .bind(guild)
            .bind(user)
            .execute(&mut *tx)
            .await?;
    }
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
    crate::modules::panneaux::clan_changed(ctx, &guild).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::cycle::service::{self as cycles, NewCycle, Opened, WipeSource};
    use crate::modules::equipes::service::{NewTeam, Role};
    use crate::modules::steam::{State, service as steam, store};
    use crate::util::time::DbTime;
    use chrono::TimeZone as _;

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("depart-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    fn at(day: u32, hour: u32) -> DbTime {
        DbTime(chrono::Utc.with_ymd_and_hms(2026, 12, day, hour, 0, 0).unwrap())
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

    async fn count(db: &SqlitePool, sql: &str, guild: &str, user: &str) -> i64 {
        let (n,): (i64,) = sqlx::query_as(sql).bind(guild).bind(user).fetch_one(db).await.unwrap();
        n
    }

    /// Lignes restantes de `user` sur `guild`, toutes tables personnelles confondues.
    async fn traces(db: &SqlitePool, guild: &str, user: &str) -> i64 {
        let mut total = 0;
        for table in PERSONAL {
            let sql = format!(r#"SELECT COUNT(*) FROM "{table}" WHERE "guildId" = ? AND "userId" = ?"#);
            total += count(db, &sql, guild, user).await;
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
        store::record_welcome(db, guild, user, at(2, 8)).await.unwrap();
        store::set_watch(db, guild, user, true).await.unwrap();
        store::record_watch_notice(db, guild, user, "autre", at(2, 21)).await.unwrap();
        store::record_watch_notice(db, guild, "autre", user, at(2, 21)).await.unwrap();
        assert!(equipes::set_slot(db, guild, user, "21 h - 1 h").await.unwrap());
        let proposal = cycles::propose(db, guild, "EU-0 2000", None, user, at(2, 10)).await.unwrap();
        assert!(cycles::vote(db, guild, user, &proposal).await.unwrap());
    }

    #[tokio::test]
    async fn leaving_the_server_erases_personal_data_of_that_server_only() {
        let (db, dir) = temp_db().await;
        fill(&db, "g1", "u1", "76561190000000001").await;
        fill(&db, "g2", "u1", "76561190000000001").await;
        fill(&db, "g1", "u2", "76561190000000002").await;
        assert!(traces(&db, "g1", "u1").await > PERSONAL.len() as i64);
        let (elsewhere, neighbour) = (traces(&db, "g2", "u1").await, traces(&db, "g1", "u2").await);

        assert_eq!(erase(&db, "g1", "u1").await.unwrap(), Erased::default());

        assert_eq!(traces(&db, "g1", "u1").await, 0);
        // Le même membre ailleurs et les autres membres d'ici gardent tout.
        assert_eq!(traces(&db, "g2", "u1").await, elsewhere);
        assert_eq!(traces(&db, "g1", "u2").await, neighbour);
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
