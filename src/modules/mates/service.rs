//! Base de la recherche de mates : recherches, places, abonnements.
//! Toute requête est bornée au serveur (`"guildId"`).

use super::{NewSearch, Slot, may_join, may_leave};
use crate::util::{ids::new_id, time::DbTime};
use anyhow::Result;
use sqlx::SqlitePool;
use std::collections::{HashMap, HashSet};

const SEARCH_COLUMNS: &str = r#""id", "guildId", "activity", "size", "note", "hostId", "createdAt", "filledAt",
    "messageId", "voiceChannelId", "closedAt", "closedById""#;

/// Une recherche, ouverte, formée ou close.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Search {
    pub id: String,
    #[sqlx(rename = "guildId")]
    pub guild_id: String,
    pub activity: String,
    pub size: i64,
    pub note: Option<String>,
    #[sqlx(rename = "hostId")]
    pub host_id: String,
    #[sqlx(rename = "createdAt")]
    pub created_at: DbTime,
    #[sqlx(rename = "filledAt")]
    pub filled_at: Option<DbTime>,
    #[sqlx(rename = "messageId")]
    pub message_id: Option<String>,
    #[sqlx(rename = "voiceChannelId")]
    pub voice_channel_id: Option<String>,
    #[sqlx(rename = "closedAt")]
    pub closed_at: Option<DbTime>,
    #[sqlx(rename = "closedById")]
    pub closed_by: Option<String>,
}

impl Search {
    /// Ni close, ni expirée (un groupe formé reste ouvert jusqu'à sa clôture).
    pub fn is_open(&self) -> bool {
        self.closed_at.is_none()
    }

    /// Ouverte et pas encore complète : on peut la rejoindre.
    pub fn is_searching(&self) -> bool {
        self.is_open() && self.filled_at.is_none()
    }

    #[cfg(test)]
    pub fn sample(id: &str, created_at: DbTime) -> Self {
        Self {
            id: id.to_owned(),
            guild_id: "g1".to_owned(),
            activity: "braquage".to_owned(),
            size: 3,
            note: Some("banque".to_owned()),
            host_id: "host".to_owned(),
            created_at,
            filled_at: None,
            message_id: None,
            voice_channel_id: None,
            closed_at: None,
            closed_by: None,
        }
    }

    pub fn slot<'a>(&'a self, members: &'a [String]) -> Slot<'a> {
        Slot { size: self.size, members, host: &self.host_id, open: self.is_searching() }
    }
}

/// Résultat d'un lancement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Launched {
    New(Box<Search>),
    /// Le lanceur est déjà dans cette recherche ouverte.
    Busy(String),
}

/// Résultat d'une demande de place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Joined {
    /// `complete` : cette place complète le groupe.
    Added {
        complete: bool,
    },
    Refused(String),
    NoSearch,
}

/// Résultat d'un départ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Left {
    Done,
    Refused(String),
    NoSearch,
}

/// Recherche encore en cours (pas complète) dont `user` fait partie.
async fn searching_with(conn: &mut sqlx::SqliteConnection, guild: &str, user: &str) -> Result<Option<String>> {
    let row: Option<(String,)> = sqlx::query_as(
        r#"SELECT s."id" FROM "MatesSearch" s
           JOIN "MatesMember" m ON m."searchId" = s."id" AND m."userId" = ?
           WHERE s."guildId" = ? AND s."closedAt" IS NULL AND s."filledAt" IS NULL
           ORDER BY s."createdAt" LIMIT 1"#,
    )
    .bind(user)
    .bind(guild)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(row.map(|(id,)| id))
}

/// Recherche en cours de `user` (une seule à la fois).
pub async fn open_search_of(db: &SqlitePool, guild: &str, user: &str) -> Result<Option<String>> {
    let mut conn = db.acquire().await?;
    searching_with(&mut conn, guild, user).await
}

/// Membres des recherches en cours (pas complètes) d'un serveur.
pub async fn busy_users(db: &SqlitePool, guild: &str) -> Result<HashSet<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"SELECT DISTINCT m."userId" FROM "MatesMember" m
           JOIN "MatesSearch" s ON s."id" = m."searchId"
           WHERE s."guildId" = ? AND s."closedAt" IS NULL AND s."filledAt" IS NULL"#,
    )
    .bind(guild)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(user,)| user).collect())
}

/// Dates des recherches lancées par `host` depuis `since` (anti-abus).
pub async fn launched_since(db: &SqlitePool, guild: &str, host: &str, since: DbTime) -> Result<Vec<DbTime>> {
    let rows: Vec<(DbTime,)> = sqlx::query_as(
        r#"SELECT "createdAt" FROM "MatesSearch" WHERE "guildId" = ? AND "hostId" = ? AND "createdAt" > ?
           ORDER BY "createdAt""#,
    )
    .bind(guild)
    .bind(host)
    .bind(since)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(at,)| at).collect())
}

/// Lance une recherche, le lanceur y prend la première place.
pub async fn launch(db: &SqlitePool, guild: &str, new: &NewSearch, host: &str, now: DbTime) -> Result<Launched> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    if let Some(id) = searching_with(&mut tx, guild, host).await? {
        return Ok(Launched::Busy(id));
    }
    let id = new_id();
    sqlx::query(
        r#"INSERT INTO "MatesSearch" ("id", "guildId", "activity", "size", "note", "hostId", "createdAt")
           VALUES (?, ?, ?, ?, ?, ?, ?)"#,
    )
    .bind(&id)
    .bind(guild)
    .bind(new.activity.code)
    .bind(new.size)
    .bind(&new.note)
    .bind(host)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    sqlx::query(r#"INSERT INTO "MatesMember" ("searchId", "guildId", "userId", "joinedAt") VALUES (?, ?, ?, ?)"#)
        .bind(&id)
        .bind(guild)
        .bind(host)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    let search = get(db, guild, &id).await?.ok_or_else(|| anyhow::anyhow!("recherche {id} introuvable"))?;
    Ok(Launched::New(Box::new(search)))
}

async fn get_with(conn: &mut sqlx::SqliteConnection, guild: &str, id: &str) -> Result<Option<Search>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {SEARCH_COLUMNS} FROM "MatesSearch" WHERE "guildId" = ? AND "id" = ?"#
    )))
    .bind(guild)
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?)
}

pub async fn get(db: &SqlitePool, guild: &str, id: &str) -> Result<Option<Search>> {
    let mut conn = db.acquire().await?;
    get_with(&mut conn, guild, id).await
}

async fn members_with(conn: &mut sqlx::SqliteConnection, guild: &str, id: &str) -> Result<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"SELECT m."userId" FROM "MatesMember" m JOIN "MatesSearch" s ON s."id" = m."searchId"
           WHERE m."guildId" = ? AND m."searchId" = ?
           ORDER BY m."userId" = s."hostId" DESC, m."joinedAt", m."userId""#,
    )
    .bind(guild)
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(|(user,)| user).collect())
}

/// Membres d'une recherche, le lanceur d'abord puis dans l'ordre d'arrivée.
pub async fn members(db: &SqlitePool, guild: &str, id: &str) -> Result<Vec<String>> {
    let mut conn = db.acquire().await?;
    members_with(&mut conn, guild, id).await
}

/// Prend une place ; la dernière place complète le groupe.
pub async fn join(db: &SqlitePool, guild: &str, id: &str, user: &str, now: DbTime) -> Result<Joined> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let Some(search) = get_with(&mut tx, guild, id).await? else { return Ok(Joined::NoSearch) };
    let members = members_with(&mut tx, guild, id).await?;
    let busy = searching_with(&mut tx, guild, user).await?.is_some_and(|other| other != id);
    let complete = match may_join(&search.slot(&members), user, busy) {
        Ok(complete) => complete,
        Err(message) => return Ok(Joined::Refused(message)),
    };
    sqlx::query(r#"INSERT INTO "MatesMember" ("searchId", "guildId", "userId", "joinedAt") VALUES (?, ?, ?, ?)"#)
        .bind(id)
        .bind(guild)
        .bind(user)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    if complete {
        sqlx::query(r#"UPDATE "MatesSearch" SET "filledAt" = ? WHERE "guildId" = ? AND "id" = ?"#)
            .bind(now)
            .bind(guild)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Joined::Added { complete })
}

/// Rend sa place dans une recherche encore en cours.
pub async fn leave(db: &SqlitePool, guild: &str, id: &str, user: &str) -> Result<Left> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let Some(search) = get_with(&mut tx, guild, id).await? else { return Ok(Left::NoSearch) };
    let members = members_with(&mut tx, guild, id).await?;
    if let Err(message) = may_leave(&search.slot(&members), user) {
        return Ok(Left::Refused(message));
    }
    sqlx::query(r#"DELETE FROM "MatesMember" WHERE "guildId" = ? AND "searchId" = ? AND "userId" = ?"#)
        .bind(guild)
        .bind(id)
        .bind(user)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Left::Done)
}

/// Clôt une recherche ouverte. `by` à `None` : close d'office. `None` si elle était déjà close.
pub async fn close(db: &SqlitePool, guild: &str, id: &str, by: Option<&str>, now: DbTime) -> Result<Option<Search>> {
    let done = sqlx::query(
        r#"UPDATE "MatesSearch" SET "closedAt" = ?, "closedById" = ?
           WHERE "guildId" = ? AND "id" = ? AND "closedAt" IS NULL"#,
    )
    .bind(now)
    .bind(by)
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Ok(None);
    }
    get(db, guild, id).await
}

/// Recherches sur le tableau (en cours ou formées), la plus récente d'abord.
pub async fn active(db: &SqlitePool, guild: &str) -> Result<Vec<Search>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {SEARCH_COLUMNS} FROM "MatesSearch" WHERE "guildId" = ? AND "closedAt" IS NULL
           ORDER BY "createdAt" DESC, "id""#
    )))
    .bind(guild)
    .fetch_all(db)
    .await?)
}

/// Recherches closes, la plus récente d'abord.
pub async fn history(db: &SqlitePool, guild: &str, limit: i64) -> Result<Vec<Search>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {SEARCH_COLUMNS} FROM "MatesSearch" WHERE "guildId" = ? AND "closedAt" IS NOT NULL
           ORDER BY "createdAt" DESC, "id" LIMIT ?"#
    )))
    .bind(guild)
    .bind(limit)
    .fetch_all(db)
    .await?)
}

/// Recherches que la tâche de fond suit, tous serveurs : celles du tableau.
pub async fn watched_everywhere(db: &SqlitePool) -> Result<Vec<Search>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {SEARCH_COLUMNS} FROM "MatesSearch" WHERE "closedAt" IS NULL ORDER BY "createdAt", "id""#
    )))
    .fetch_all(db)
    .await?)
}

pub async fn set_message(db: &SqlitePool, guild: &str, id: &str, message_id: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "MatesSearch" SET "messageId" = ? WHERE "guildId" = ? AND "id" = ?"#)
        .bind(message_id)
        .bind(guild)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Note le vocal temporaire du groupe (sa suppression revient aux vocaux).
pub async fn set_voice(db: &SqlitePool, guild: &str, id: &str, channel: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "MatesSearch" SET "voiceChannelId" = ? WHERE "guildId" = ? AND "id" = ?"#)
        .bind(channel)
        .bind(guild)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Activités auxquelles `user` est abonné, par code.
pub async fn subscriptions(db: &SqlitePool, guild: &str, user: &str) -> Result<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"SELECT "activity" FROM "MatesSubscription" WHERE "guildId" = ? AND "userId" = ? ORDER BY "activity""#,
    )
    .bind(guild)
    .bind(user)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(activity,)| activity).collect())
}

/// Remplace les abonnements de `user` (codes déjà vérifiés).
pub async fn set_subscriptions(db: &SqlitePool, guild: &str, user: &str, codes: &[&str], now: DbTime) -> Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query(r#"DELETE FROM "MatesSubscription" WHERE "guildId" = ? AND "userId" = ?"#)
        .bind(guild)
        .bind(user)
        .execute(&mut *tx)
        .await?;
    for code in codes {
        sqlx::query(
            r#"INSERT INTO "MatesSubscription" ("guildId", "userId", "activity", "createdAt") VALUES (?, ?, ?, ?)
               ON CONFLICT DO NOTHING"#,
        )
        .bind(guild)
        .bind(user)
        .bind(code)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Abonne ou désabonne `user` d'une activité ; renvoie `true` s'il est maintenant abonné.
pub async fn toggle_subscription(db: &SqlitePool, guild: &str, user: &str, code: &str, now: DbTime) -> Result<bool> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let removed =
        sqlx::query(r#"DELETE FROM "MatesSubscription" WHERE "guildId" = ? AND "userId" = ? AND "activity" = ?"#)
            .bind(guild)
            .bind(user)
            .bind(code)
            .execute(&mut *tx)
            .await?;
    if removed.rows_affected() == 0 {
        sqlx::query(
            r#"INSERT INTO "MatesSubscription" ("guildId", "userId", "activity", "createdAt") VALUES (?, ?, ?, ?)
               ON CONFLICT DO NOTHING"#,
        )
        .bind(guild)
        .bind(user)
        .bind(code)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(removed.rows_affected() == 0)
}

/// Abonnés d'une activité.
pub async fn subscribers(db: &SqlitePool, guild: &str, code: &str) -> Result<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"SELECT "userId" FROM "MatesSubscription" WHERE "guildId" = ? AND "activity" = ? ORDER BY "userId""#,
    )
    .bind(guild)
    .bind(code)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(user,)| user).collect())
}

/// Coéquipiers de chaque membre d'une équipe d'un cycle en cours (titulaires et remplaçants).
pub async fn teammates(db: &SqlitePool, guild: &str) -> Result<HashMap<String, Vec<String>>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        r#"SELECT DISTINCT a."userId", b."userId" FROM "TeamMember" a
           JOIN "TeamMember" b ON b."teamId" = a."teamId" AND b."userId" <> a."userId"
           JOIN "Team" t ON t."id" = a."teamId"
           JOIN "Cycle" c ON c."id" = t."cycleId" AND c."closedAt" IS NULL
           WHERE t."guildId" = ? ORDER BY a."userId", b."userId""#,
    )
    .bind(guild)
    .fetch_all(db)
    .await?;
    let mut mates: HashMap<String, Vec<String>> = HashMap::new();
    for (user, mate) in rows {
        mates.entry(user).or_default().push(mate);
    }
    Ok(mates)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::cycle::service::{self as cycles, NewCycle, Opened, WipeSource};
    use crate::modules::equipes::service::{self as equipes, Created, NewTeam, Role};
    use crate::modules::mates::parse_search;

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("mates-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    fn at(hour: i8, minute: i8) -> DbTime {
        crate::util::time::utc(2026, 12, 5, hour, minute, 0)
    }

    fn trio() -> NewSearch {
        parse_search("braquage", None, Some("banque")).unwrap()
    }

    async fn launched(db: &SqlitePool, guild: &str, host: &str, new: &NewSearch) -> Search {
        match launch(db, guild, new, host, at(20, 0)).await.unwrap() {
            Launched::New(search) => *search,
            Launched::Busy(_) => panic!("recherche non lancée"),
        }
    }

    #[tokio::test]
    async fn a_search_fills_up_and_is_formed_when_complete() {
        let (db, dir) = temp_db().await;
        let search = launched(&db, "g1", "host", &trio()).await;
        assert_eq!((search.activity.as_str(), search.size, search.note.as_deref()), ("braquage", 3, Some("banque")));
        assert_eq!(members(&db, "g1", &search.id).await.unwrap(), ["host"]);
        // Une seule recherche ouverte à la fois, lancée ou rejointe.
        assert!(
            matches!(launch(&db, "g1", &trio(), "host", at(20, 1)).await.unwrap(), Launched::Busy(id) if id == search.id)
        );

        assert_eq!(join(&db, "g1", &search.id, "u2", at(20, 2)).await.unwrap(), Joined::Added { complete: false });
        assert!(matches!(join(&db, "g1", &search.id, "u2", at(20, 3)).await.unwrap(), Joined::Refused(_)));
        assert_eq!(join(&db, "g2", &search.id, "u3", at(20, 3)).await.unwrap(), Joined::NoSearch, "borné au serveur");
        // u4 est dans une autre recherche : il ne rejoint pas celle-ci.
        let other = launched(&db, "g1", "u4", &trio()).await;
        let Joined::Refused(busy) = join(&db, "g1", &search.id, "u4", at(20, 3)).await.unwrap() else { panic!() };
        assert!(busy.contains("autre recherche"), "{busy}");

        assert_eq!(join(&db, "g1", &search.id, "u3", at(20, 4)).await.unwrap(), Joined::Added { complete: true });
        assert_eq!(members(&db, "g1", &search.id).await.unwrap(), ["host", "u2", "u3"]);
        let formed = get(&db, "g1", &search.id).await.unwrap().unwrap();
        assert_eq!((formed.filled_at, formed.is_open()), (Some(at(20, 4)), true));
        assert!(matches!(join(&db, "g1", &search.id, "u5", at(20, 5)).await.unwrap(), Joined::Refused(_)));
        // Un membre du groupe formé quitte le serveur : la place libérée ne se reprend pas.
        sqlx::query(r#"DELETE FROM "MatesMember" WHERE "userId" = 'u3'"#).execute(&db).await.unwrap();
        assert!(matches!(join(&db, "g1", &search.id, "u5", at(20, 6)).await.unwrap(), Joined::Refused(_)));
        // Groupe formé : ses membres sont libres de chercher ailleurs.
        assert_eq!(open_search_of(&db, "g1", "u2").await.unwrap(), None);
        assert_eq!(open_search_of(&db, "g1", "u4").await.unwrap(), Some(other.id.clone()));
        assert_eq!(busy_users(&db, "g1").await.unwrap(), HashSet::from(["u4".to_owned()]));
        assert_eq!(active(&db, "g1").await.unwrap().len(), 2);
        assert!(active(&db, "g2").await.unwrap().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn members_leave_an_open_search_and_the_host_closes_it() {
        let (db, dir) = temp_db().await;
        let search = launched(&db, "g1", "host", &trio()).await;
        join(&db, "g1", &search.id, "u2", at(20, 1)).await.unwrap();
        assert_eq!(leave(&db, "g2", &search.id, "u2").await.unwrap(), Left::NoSearch);
        assert!(matches!(leave(&db, "g1", &search.id, "host").await.unwrap(), Left::Refused(_)));
        assert_eq!(leave(&db, "g1", &search.id, "u2").await.unwrap(), Left::Done);
        assert_eq!(members(&db, "g1", &search.id).await.unwrap(), ["host"]);

        assert_eq!(close(&db, "g2", &search.id, Some("x"), at(20, 5)).await.unwrap(), None);
        let closed = close(&db, "g1", &search.id, Some("host"), at(20, 5)).await.unwrap().unwrap();
        assert_eq!((closed.closed_at, closed.closed_by.as_deref()), (Some(at(20, 5)), Some("host")));
        assert_eq!(close(&db, "g1", &search.id, None, at(20, 6)).await.unwrap(), None, "déjà close");
        assert!(matches!(join(&db, "g1", &search.id, "u3", at(20, 7)).await.unwrap(), Joined::Refused(_)));
        assert!(active(&db, "g1").await.unwrap().is_empty());
        assert_eq!(history(&db, "g1", 10).await.unwrap(), vec![closed]);
        // Close : le lanceur peut chercher à nouveau.
        assert!(matches!(launch(&db, "g1", &trio(), "host", at(20, 8)).await.unwrap(), Launched::New(_)));
        // Lancements de l'heure écoulée, pour l'anti-abus ; un autre serveur ne compte pas.
        assert_eq!(launched_since(&db, "g1", "host", at(19, 30)).await.unwrap(), [at(20, 0), at(20, 8)]);
        assert!(launched_since(&db, "g2", "host", at(19, 30)).await.unwrap().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn the_background_task_sees_every_search_still_on_the_board() {
        let (db, dir) = temp_db().await;
        let first = launched(&db, "g1", "host", &trio()).await;
        let second = launched(&db, "g2", "host", &trio()).await;
        set_message(&db, "g1", &first.id, "m1").await.unwrap();
        set_voice(&db, "g1", &first.id, "v1").await.unwrap();
        set_message(&db, "g2", &first.id, "m2").await.unwrap();
        let seen = get(&db, "g1", &first.id).await.unwrap().unwrap();
        assert_eq!((seen.message_id.as_deref(), seen.voice_channel_id.as_deref()), (Some("m1"), Some("v1")));
        assert_eq!(watched_everywhere(&db).await.unwrap().len(), 2);
        close(&db, "g2", &second.id, None, at(21, 0)).await.unwrap();
        assert_eq!(watched_everywhere(&db).await.unwrap(), vec![seen]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn subscriptions_are_per_activity_and_per_guild() {
        let (db, dir) = temp_db().await;
        assert!(toggle_subscription(&db, "g1", "u1", "braquage", at(20, 0)).await.unwrap());
        assert!(toggle_subscription(&db, "g1", "u2", "braquage", at(20, 0)).await.unwrap());
        assert!(toggle_subscription(&db, "g2", "u3", "braquage", at(20, 0)).await.unwrap());
        assert_eq!(subscribers(&db, "g1", "braquage").await.unwrap(), ["u1", "u2"]);
        assert!(!toggle_subscription(&db, "g1", "u2", "braquage", at(20, 1)).await.unwrap(), "second clic : coupé");
        // Deux clics simultanés : pas d'erreur, un seul abonnement au plus.
        let (a, b) = tokio::join!(
            toggle_subscription(&db, "g1", "u4", "cargo", at(20, 1)),
            toggle_subscription(&db, "g1", "u4", "cargo", at(20, 1))
        );
        assert!(a.is_ok() && b.is_ok());
        assert!(subscribers(&db, "g1", "cargo").await.unwrap().len() <= 1);
        assert_eq!(subscribers(&db, "g1", "braquage").await.unwrap(), ["u1"]);

        set_subscriptions(&db, "g1", "u1", &["cargo", "raid"], at(20, 2)).await.unwrap();
        assert_eq!(subscriptions(&db, "g1", "u1").await.unwrap(), ["cargo", "raid"]);
        assert!(subscribers(&db, "g1", "braquage").await.unwrap().is_empty());
        set_subscriptions(&db, "g1", "u1", &[], at(20, 3)).await.unwrap();
        assert!(subscriptions(&db, "g1", "u1").await.unwrap().is_empty());
        assert_eq!(subscriptions(&db, "g2", "u3").await.unwrap(), ["braquage"]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn teammates_are_read_from_the_teams_of_the_running_cycles() {
        let (db, dir) = temp_db().await;
        let new = NewCycle {
            guild: "g1",
            server_id: "EU-0 1810",
            server_name: None,
            opened_at: at(10, 0),
            wipe_at: crate::util::time::utc(2026, 12, 12, 10, 0, 0),
            source: WipeSource::Computed,
            by: "lead",
        };
        let Opened::New(cycle) = cycles::open(&db, new, at(10, 0)).await.unwrap() else { panic!("cycle") };
        let team = NewTeam { guild: "g1", cycle_id: &cycle.id, name: "Alpha", color: None, captain: "u1" };
        let Created::Team(team) = equipes::create(&db, team, at(11, 0)).await.unwrap() else { panic!("équipe") };
        equipes::join(&db, "g1", &team.id, "u2", Role::Remplacant, at(11, 0)).await.unwrap();
        let mates = teammates(&db, "g1").await.unwrap();
        assert_eq!(mates.get("u1"), Some(&vec!["u2".to_owned()]));
        assert_eq!(mates.get("u2"), Some(&vec!["u1".to_owned()]));
        assert!(teammates(&db, "g2").await.unwrap().is_empty());
        cycles::close(&db, "g1", &cycle.id, at(12, 0)).await.unwrap();
        assert!(teammates(&db, "g1").await.unwrap().is_empty(), "cycle clos : plus d'équipe");
        std::fs::remove_dir_all(dir).ok();
    }
}
