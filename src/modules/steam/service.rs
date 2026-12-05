//! Liaisons Steam, présence et sessions de jeu en base.

use super::State;
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

/// Compte Steam lié à un membre.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Link {
    #[sqlx(rename = "userId")]
    pub user_id: String,
    #[sqlx(rename = "steamId")]
    pub steam_id: String,
    #[sqlx(rename = "personaName")]
    pub persona_name: Option<String>,
    #[sqlx(rename = "avatarUrl")]
    pub avatar_url: Option<String>,
    /// Prouvée par la connexion Steam (sinon saisie par le staff).
    pub verified: bool,
    /// Masquée aux autres membres.
    pub hidden: bool,
}

/// Liaison à poser.
pub struct NewLink<'a> {
    pub guild: &'a str,
    pub user: &'a str,
    pub steam_id: &'a str,
    pub verified: bool,
    /// Qui pose la liaison : le membre lui-même, ou le staff.
    pub by: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkOutcome {
    Linked,
    /// Ce compte Steam est déjà celui d'un autre membre du serveur.
    TakenBy(String),
}

const LINK_COLUMNS: &str = r#""userId", "steamId", "personaName", "avatarUrl", "verified", "hidden""#;

pub async fn link_of(db: &SqlitePool, guild: &str, user: &str) -> Result<Option<Link>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {LINK_COLUMNS} FROM "SteamLink" WHERE "guildId" = ? AND "userId" = ?"#
    )))
    .bind(guild)
    .bind(user)
    .fetch_optional(db)
    .await?)
}

pub async fn link(db: &SqlitePool, new: NewLink<'_>) -> Result<LinkOutcome> {
    let holder: Option<(String,)> =
        sqlx::query_as(r#"SELECT "userId" FROM "SteamLink" WHERE "guildId" = ? AND "steamId" = ? AND "userId" <> ?"#)
            .bind(new.guild)
            .bind(new.steam_id)
            .bind(new.user)
            .fetch_optional(db)
            .await?;
    if let Some((holder,)) = holder {
        return Ok(LinkOutcome::TakenBy(holder));
    }
    // Changer de compte efface le nom et l'avatar de l'ancien ; le choix de masquage reste.
    sqlx::query(
        r#"INSERT INTO "SteamLink" ("guildId", "userId", "steamId", "verified", "linkedById", "linkedAt")
           VALUES (?, ?, ?, ?, ?, ?)
           ON CONFLICT ("guildId", "userId") DO UPDATE SET
               "personaName" = CASE WHEN "steamId" = excluded."steamId" THEN "personaName" END,
               "avatarUrl" = CASE WHEN "steamId" = excluded."steamId" THEN "avatarUrl" END,
               "steamId" = excluded."steamId", "verified" = excluded."verified",
               "linkedById" = excluded."linkedById", "linkedAt" = excluded."linkedAt""#,
    )
    .bind(new.guild)
    .bind(new.user)
    .bind(new.steam_id)
    .bind(new.verified)
    .bind(new.by)
    .bind(DbTime::now())
    .execute(db)
    .await?;
    Ok(LinkOutcome::Linked)
}

/// Ce qu'une observation a changé pour un membre.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub state_changed: bool,
    /// Une session de jeu vient de commencer.
    pub started: bool,
    /// La session de jeu en cours vient de se terminer.
    pub ended: bool,
}

/// Enregistre l'état que Steam montre d'un membre à l'instant `now` : dernier
/// état vu, et ouverture ou fermeture de sa session de jeu. Rien n'est écrit
/// si le membre n'est plus lié (délié ou parti pendant la relève) : la
/// vérification et les écritures forment une seule transaction.
pub async fn observe(db: &SqlitePool, guild: &str, user: &str, state: &State, now: DbTime) -> Result<Change> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let linked: Option<(i64,)> = sqlx::query_as(r#"SELECT 1 FROM "SteamLink" WHERE "guildId" = ? AND "userId" = ?"#)
        .bind(guild)
        .bind(user)
        .fetch_optional(&mut *tx)
        .await?;
    if linked.is_none() {
        return Ok(Change::default());
    }
    let previous: Option<(String,)> =
        sqlx::query_as(r#"SELECT "state" FROM "SteamPresence" WHERE "guildId" = ? AND "userId" = ?"#)
            .bind(guild)
            .bind(user)
            .fetch_optional(&mut *tx)
            .await?;
    let mut change =
        Change { state_changed: previous.is_none_or(|(code,)| code != state.code()), ..Default::default() };
    // "since" ne bouge que si l'état change.
    sqlx::query(
        r#"INSERT INTO "SteamPresence" ("guildId", "userId", "state", "gameName", "since", "checkedAt")
           VALUES (?, ?, ?, ?, ?, ?)
           ON CONFLICT ("guildId", "userId") DO UPDATE SET
               "since" = CASE WHEN "state" = excluded."state" THEN "since" ELSE excluded."since" END,
               "state" = excluded."state", "gameName" = excluded."gameName", "checkedAt" = excluded."checkedAt""#,
    )
    .bind(guild)
    .bind(user)
    .bind(state.code())
    .bind(state.game_name())
    .bind(now)
    .bind(now)
    .execute(&mut *tx)
    .await?;

    let open: Option<(i64,)> =
        sqlx::query_as(r#"SELECT "id" FROM "PlaySession" WHERE "guildId" = ? AND "userId" = ? AND "endedAt" IS NULL"#)
            .bind(guild)
            .bind(user)
            .fetch_optional(&mut *tx)
            .await?;
    match (state, open) {
        (State::InGame, Some((id,))) => {
            sqlx::query(r#"UPDATE "PlaySession" SET "lastSeenAt" = ? WHERE "id" = ?"#)
                .bind(now)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        (State::InGame, None) => {
            sqlx::query(
                r#"INSERT INTO "PlaySession" ("guildId", "userId", "startedAt", "lastSeenAt") VALUES (?, ?, ?, ?)"#,
            )
            .bind(guild)
            .bind(user)
            .bind(now)
            .bind(now)
            .execute(&mut *tx)
            .await?;
            change.started = true;
        }
        (_, Some((id,))) => {
            sqlx::query(r#"UPDATE "PlaySession" SET "lastSeenAt" = ?, "endedAt" = ? WHERE "id" = ?"#)
                .bind(now)
                .bind(now)
                .bind(id)
                .execute(&mut *tx)
                .await?;
            change.ended = true;
        }
        (_, None) => {}
    }
    tx.commit().await?;
    Ok(change)
}

/// Temps de jeu d'un membre entre `from` et `to`, en secondes. Une session en
/// cours compte jusqu'à la dernière fois où le membre a été vu en jeu.
pub async fn playtime(db: &SqlitePool, guild: &str, user: &str, from: DbTime, to: DbTime) -> Result<i64> {
    let sessions: Vec<(DbTime, DbTime)> = sqlx::query_as(
        r#"SELECT "startedAt", COALESCE("endedAt", "lastSeenAt") FROM "PlaySession"
           WHERE "guildId" = ? AND "userId" = ? AND "startedAt" < ? AND COALESCE("endedAt", "lastSeenAt") > ?"#,
    )
    .bind(guild)
    .bind(user)
    .bind(to)
    .bind(from)
    .fetch_all(db)
    .await?;
    Ok(sessions.into_iter().map(|(start, end)| (end.0.min(to.0) - start.0.max(from.0)).as_secs().max(0)).sum())
}

/// `observe` pour les tests : lie d'abord le membre s'il ne l'est pas.
#[cfg(test)]
pub async fn observe_linked(db: &SqlitePool, guild: &str, user: &str, state: &State, now: DbTime) -> Result<Change> {
    sqlx::query(
        r#"INSERT INTO "SteamLink" ("guildId", "userId", "steamId", "verified", "linkedById", "linkedAt")
           VALUES (?1, ?2, 'test-' || ?2, 1, ?2, ?3) ON CONFLICT DO NOTHING"#,
    )
    .bind(guild)
    .bind(user)
    .bind(now)
    .execute(db)
    .await?;
    observe(db, guild, user, state, now).await
}

/// Ferme les sessions en cours dont le membre n'a plus été vu depuis `gap`
/// (arrêt du bot) : elles se terminent à leur dernier passage. Renvoie leur nombre.
pub async fn close_stale_sessions(db: &SqlitePool, now: DbTime, gap: jiff::SignedDuration) -> Result<u64> {
    let closed = sqlx::query(
        r#"UPDATE "PlaySession" SET "endedAt" = "lastSeenAt" WHERE "endedAt" IS NULL AND "lastSeenAt" < ?"#,
    )
    .bind(DbTime(now.0 - gap))
    .execute(db)
    .await?;
    Ok(closed.rows_affected())
}

/// Membre lié, avec ce que Steam en montrait au dernier passage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Presence {
    pub link: Link,
    pub state: State,
    /// Début de cet état.
    pub since: DbTime,
}

/// Tous les membres liés d'un serveur, par identifiant. Un membre que Steam
/// n'a pas encore renseigné est hors ligne depuis sa liaison.
pub async fn roster(db: &SqlitePool, guild: &str) -> Result<Vec<Presence>> {
    type Row = (
        String,
        String,
        Option<String>,
        Option<String>,
        bool,
        bool,
        DbTime,
        Option<String>,
        Option<String>,
        Option<DbTime>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        r#"SELECT l."userId", l."steamId", l."personaName", l."avatarUrl", l."verified", l."hidden", l."linkedAt",
                  p."state", p."gameName", p."since"
           FROM "SteamLink" l
           LEFT JOIN "SteamPresence" p ON p."guildId" = l."guildId" AND p."userId" = l."userId"
           WHERE l."guildId" = ? ORDER BY l."userId""#,
    )
    .bind(guild)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(user_id, steam_id, persona_name, avatar_url, verified, hidden, linked_at, state, game, since)| {
            Presence {
                link: Link { user_id, steam_id, persona_name, avatar_url, verified, hidden },
                state: state.map_or(State::Offline, |code| State::from_stored(&code, game)),
                since: since.unwrap_or(linked_at),
            }
        })
        .collect())
}

/// Délie un membre et efface tout ce qui en découle. `false` s'il n'était pas lié.
pub async fn unlink(db: &SqlitePool, guild: &str, user: &str) -> Result<bool> {
    let mut tx = db.begin().await?;
    let removed = sqlx::query(r#"DELETE FROM "SteamLink" WHERE "guildId" = ? AND "userId" = ?"#)
        .bind(guild)
        .bind(user)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    for table in ["SteamPresence", "PlaySession", "SteamWelcome", "SteamWatch", "SteamPlaytime"] {
        sqlx::query(sqlx::AssertSqlSafe(format!(r#"DELETE FROM "{table}" WHERE "guildId" = ? AND "userId" = ?"#)))
            .bind(guild)
            .bind(user)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(removed > 0)
}

/// Mémorise le nom et l'avatar Steam d'un membre lié (lus à chaque passage).
pub async fn remember_identity(
    db: &SqlitePool,
    guild: &str,
    user: &str,
    persona_name: &str,
    avatar_url: Option<&str>,
) -> Result<()> {
    sqlx::query(r#"UPDATE "SteamLink" SET "personaName" = ?, "avatarUrl" = ? WHERE "guildId" = ? AND "userId" = ?"#)
        .bind(persona_name)
        .bind(avatar_url)
        .bind(guild)
        .bind(user)
        .execute(db)
        .await?;
    Ok(())
}

/// Masque ou montre le lien Steam aux autres membres. `false` si le membre n'est pas lié.
pub async fn set_hidden(db: &SqlitePool, guild: &str, user: &str, hidden: bool) -> Result<bool> {
    let updated = sqlx::query(r#"UPDATE "SteamLink" SET "hidden" = ? WHERE "guildId" = ? AND "userId" = ?"#)
        .bind(hidden)
        .bind(guild)
        .bind(user)
        .execute(db)
        .await?;
    Ok(updated.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEAM_A: &str = "76561198000000001";
    const STEAM_B: &str = "76561198000000002";

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("steam-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    #[tokio::test]
    async fn a_member_links_a_steam_account() {
        let (db, dir) = temp_db().await;
        assert!(link_of(&db, "g1", "u1").await.unwrap().is_none());

        let outcome =
            link(&db, NewLink { guild: "g1", user: "u1", steam_id: STEAM_A, verified: true, by: "u1" }).await.unwrap();
        assert_eq!(outcome, LinkOutcome::Linked);

        let found = link_of(&db, "g1", "u1").await.unwrap().unwrap();
        assert_eq!((found.steam_id.as_str(), found.verified, found.hidden), (STEAM_A, true, false));
        // Borné au serveur : la liaison n'existe pas ailleurs.
        assert!(link_of(&db, "g2", "u1").await.unwrap().is_none());

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    fn new<'a>(user: &'a str, steam_id: &'a str) -> NewLink<'a> {
        NewLink { guild: "g1", user, steam_id, verified: true, by: user }
    }

    #[tokio::test]
    async fn a_steam_account_serves_one_member_only() {
        let (db, dir) = temp_db().await;
        link(&db, new("u1", STEAM_A)).await.unwrap();

        // Un autre membre du même serveur ne peut pas prendre ce compte.
        assert_eq!(link(&db, new("u2", STEAM_A)).await.unwrap(), LinkOutcome::TakenBy("u1".into()));
        assert!(link_of(&db, "g1", "u2").await.unwrap().is_none());
        // Sur un autre serveur, le même compte est libre.
        let elsewhere = NewLink { guild: "g2", ..new("u2", STEAM_A) };
        assert_eq!(link(&db, elsewhere).await.unwrap(), LinkOutcome::Linked);

        // Le membre change de compte : l'ancien est remplacé, et redevient libre.
        assert_eq!(link(&db, new("u1", STEAM_B)).await.unwrap(), LinkOutcome::Linked);
        assert_eq!(link_of(&db, "g1", "u1").await.unwrap().unwrap().steam_id, STEAM_B);
        assert_eq!(link(&db, new("u2", STEAM_A)).await.unwrap(), LinkOutcome::Linked);
        // Relier le même compte ne change rien.
        assert_eq!(link(&db, new("u1", STEAM_B)).await.unwrap(), LinkOutcome::Linked);

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    fn at(minutes: i64) -> DbTime {
        DbTime(crate::util::time::utc(2026, 12, 5, 18, 0, 0).0 + jiff::SignedDuration::from_mins(minutes))
    }

    #[tokio::test]
    async fn play_sessions_follow_what_steam_shows() {
        let (db, dir) = temp_db().await;
        let see = |state: State, minutes: i64| {
            let db = db.clone();
            async move { observe_linked(&db, "g1", "u1", &state, at(minutes)).await.unwrap() }
        };

        // Vu en jeu : une session commence.
        assert_eq!(see(State::InGame, 0).await, Change { state_changed: true, started: true, ended: false });
        // Toujours en jeu une minute plus tard : rien ne change.
        assert_eq!(see(State::InGame, 1).await, Change::default());
        assert_eq!(see(State::InGame, 10).await, Change::default());
        // En cours : le temps compte jusqu'au dernier passage.
        assert_eq!(playtime(&db, "g1", "u1", at(-60), at(600)).await.unwrap(), 10 * 60);

        // Parti sur un autre jeu : la session se ferme.
        assert_eq!(
            see(State::Other("Rust".into()), 30).await,
            Change { state_changed: true, started: false, ended: true }
        );
        assert_eq!(playtime(&db, "g1", "u1", at(-60), at(600)).await.unwrap(), 30 * 60);
        // Hors ligne ensuite : l'état change, pas les sessions.
        assert_eq!(see(State::Offline, 31).await, Change { state_changed: true, started: false, ended: false });

        // Seconde session : les temps s'ajoutent.
        see(State::InGame, 60).await;
        see(State::Offline, 75).await;
        assert_eq!(playtime(&db, "g1", "u1", at(-60), at(600)).await.unwrap(), 45 * 60);
        // Une fenêtre ne compte que la part des sessions qu'elle recouvre.
        assert_eq!(playtime(&db, "g1", "u1", at(20), at(65)).await.unwrap(), 15 * 60);
        // Borné au membre et au serveur.
        assert_eq!(playtime(&db, "g1", "u2", at(-60), at(600)).await.unwrap(), 0);
        assert_eq!(playtime(&db, "g2", "u1", at(-60), at(600)).await.unwrap(), 0);

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_session_left_open_by_a_stop_ends_when_last_seen() {
        let (db, dir) = temp_db().await;
        observe_linked(&db, "g1", "u1", &State::InGame, at(0)).await.unwrap();
        observe_linked(&db, "g1", "u1", &State::InGame, at(10)).await.unwrap();
        observe_linked(&db, "g1", "u2", &State::InGame, at(118)).await.unwrap();

        // Le bot redémarre deux heures plus tard : au-delà de 5 minutes sans nouvelle, la session est close.
        assert_eq!(close_stale_sessions(&db, at(120), jiff::SignedDuration::from_mins(5)).await.unwrap(), 1);
        // Toujours en jeu au redémarrage : c'est une nouvelle session, le trou n'est pas compté.
        let change = observe_linked(&db, "g1", "u1", &State::InGame, at(121)).await.unwrap();
        assert!(change.started && !change.state_changed);
        observe_linked(&db, "g1", "u1", &State::Offline, at(131)).await.unwrap();
        assert_eq!(playtime(&db, "g1", "u1", at(-60), at(600)).await.unwrap(), 20 * 60);
        // Une session vue il y a moins de 5 minutes continue.
        assert_eq!(observe_linked(&db, "g1", "u2", &State::InGame, at(121)).await.unwrap(), Change::default());

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn the_roster_shows_each_linked_member_and_unlinking_erases_them() {
        let (db, dir) = temp_db().await;
        link(&db, new("u1", STEAM_A)).await.unwrap();
        link(&db, new("u2", STEAM_B)).await.unwrap();
        observe_linked(&db, "g1", "u1", &State::InGame, at(0)).await.unwrap();
        observe_linked(&db, "g1", "u1", &State::InGame, at(5)).await.unwrap();

        let seen = roster(&db, "g1").await.unwrap();
        let summary: Vec<(&str, &State)> = seen.iter().map(|p| (p.link.user_id.as_str(), &p.state)).collect();
        // Jamais observé : hors ligne tant que Steam n'a rien dit.
        assert_eq!(summary, [("u1", &State::InGame), ("u2", &State::Offline)]);
        assert_eq!(seen[0].since, at(0), "depuis le début de l'état, pas le dernier passage");
        assert!(roster(&db, "g2").await.unwrap().is_empty());

        // Se délier efface la liaison, l'état et les sessions de jeu.
        assert!(unlink(&db, "g1", "u1").await.unwrap());
        assert!(!unlink(&db, "g1", "u1").await.unwrap(), "déjà délié");
        assert!(link_of(&db, "g1", "u1").await.unwrap().is_none());
        assert_eq!(playtime(&db, "g1", "u1", at(-60), at(600)).await.unwrap(), 0);
        let left: Vec<String> = roster(&db, "g1").await.unwrap().into_iter().map(|p| p.link.user_id).collect();
        assert_eq!(left, ["u2"]);
        // Relié plus tard, il repart de zéro.
        link(&db, new("u1", STEAM_A)).await.unwrap();
        assert_eq!(roster(&db, "g1").await.unwrap()[0].state, State::Offline);

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_link_remembers_the_steam_name_and_can_be_hidden() {
        let (db, dir) = temp_db().await;
        link(&db, new("u1", STEAM_A)).await.unwrap();

        remember_identity(&db, "g1", "u1", "Robot", Some("https://avatars.example/robot.jpg")).await.unwrap();
        assert!(set_hidden(&db, "g1", "u1", true).await.unwrap());
        let found = link_of(&db, "g1", "u1").await.unwrap().unwrap();
        assert_eq!(found.persona_name.as_deref(), Some("Robot"));
        assert_eq!(found.avatar_url.as_deref(), Some("https://avatars.example/robot.jpg"));
        assert!(found.hidden);

        // Changer de compte : le nom de l'ancien compte ne reste pas, le choix de masquage si.
        link(&db, new("u1", STEAM_B)).await.unwrap();
        let found = link_of(&db, "g1", "u1").await.unwrap().unwrap();
        assert_eq!((found.persona_name, found.hidden), (None, true));
        // Rien à masquer pour un membre non lié.
        assert!(!set_hidden(&db, "g1", "u9", true).await.unwrap());

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
