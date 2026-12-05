//! Base des minuteurs : réglages du serveur, améliorations, minuteurs.
//! Toute requête est bornée au serveur (`"guildId"`), sauf la relève de la
//! tâche de fond (minuteurs échus, oubli des vieux minuteurs).

use super::{Durations, Kind, Setting, Upgrades};
use crate::util::{ids::new_id, time::DbTime};
use anyhow::Result;
use jiff::SignedDuration;
use sqlx::SqlitePool;

const TIMER_COLUMNS: &str = r#""id", "guildId", "userId", "kind", "name", "seconds", "custom", "startedAt", "dueAt",
    "notifiedAt""#;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Timer {
    pub id: String,
    #[sqlx(rename = "guildId")]
    pub guild_id: String,
    #[sqlx(rename = "userId")]
    pub user_id: String,
    pub kind: String,
    pub name: String,
    pub seconds: i64,
    pub custom: bool,
    #[sqlx(rename = "startedAt")]
    pub started_at: DbTime,
    #[sqlx(rename = "dueAt")]
    pub due_at: DbTime,
    #[sqlx(rename = "notifiedAt")]
    pub notified_at: Option<DbTime>,
}

impl Timer {
    /// Type du minuteur ; un code inconnu (base modifiée à la main) se lit « Culture ».
    pub fn kind(&self) -> Kind {
        Kind::from_code(&self.kind).unwrap_or(Kind::Culture)
    }

    /// En cours : pas encore de message privé d'échéance.
    pub fn is_running(&self) -> bool {
        self.notified_at.is_none()
    }

    pub fn duration(&self) -> SignedDuration {
        SignedDuration::from_secs(self.seconds)
    }
}

/// Minuteur à lancer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewTimer {
    pub kind: Kind,
    pub name: String,
    pub duration: SignedDuration,
    /// Durée saisie à la main.
    pub custom: bool,
}

/// Réglages du serveur.
pub async fn durations(db: &SqlitePool, guild: &str) -> Result<Durations> {
    let rows: Vec<(String, i64)> = sqlx::query_as(r#"SELECT "key", "value" FROM "TimerSetting" WHERE "guildId" = ?"#)
        .bind(guild)
        .fetch_all(db)
        .await?;
    Ok(Durations::from_rows(rows))
}

/// Change un réglage (valeur déjà vérifiée).
pub async fn set_setting(
    db: &SqlitePool,
    guild: &str,
    setting: Setting,
    value: i64,
    by: &str,
    now: DbTime,
) -> Result<()> {
    sqlx::query(
        r#"INSERT INTO "TimerSetting" ("guildId", "key", "value", "updatedById", "updatedAt") VALUES (?, ?, ?, ?, ?)
           ON CONFLICT ("guildId", "key") DO UPDATE SET
               "value" = excluded."value", "updatedById" = excluded."updatedById", "updatedAt" = excluded."updatedAt""#,
    )
    .bind(guild)
    .bind(setting.key())
    .bind(value)
    .bind(by)
    .bind(now)
    .execute(db)
    .await?;
    Ok(())
}

/// Améliorations d'une personne ; rien d'enregistré : aucune.
pub async fn upgrades(db: &SqlitePool, guild: &str, user: &str) -> Result<Upgrades> {
    let row: Option<(bool, bool, bool, i64, i64)> = sqlx::query_as(
        r#"SELECT "fan", "pump", "uvLamp", "reactor", "tools" FROM "TimerUpgrade"
           WHERE "guildId" = ? AND "userId" = ?"#,
    )
    .bind(guild)
    .bind(user)
    .fetch_optional(db)
    .await?;
    Ok(row.map_or_else(Upgrades::default, |(fan, pump, uv_lamp, reactor, tools)| Upgrades {
        fan,
        pump,
        uv_lamp,
        reactor,
        tools,
    }))
}

/// Mémorise les améliorations (déjà vérifiées).
pub async fn save_upgrades(db: &SqlitePool, guild: &str, user: &str, upgrades: &Upgrades, now: DbTime) -> Result<()> {
    sqlx::query(
        r#"INSERT INTO "TimerUpgrade" ("guildId", "userId", "fan", "pump", "uvLamp", "reactor", "tools", "updatedAt")
           VALUES (?, ?, ?, ?, ?, ?, ?, ?)
           ON CONFLICT ("guildId", "userId") DO UPDATE SET
               "fan" = excluded."fan", "pump" = excluded."pump", "uvLamp" = excluded."uvLamp",
               "reactor" = excluded."reactor", "tools" = excluded."tools", "updatedAt" = excluded."updatedAt""#,
    )
    .bind(guild)
    .bind(user)
    .bind(upgrades.fan)
    .bind(upgrades.pump)
    .bind(upgrades.uv_lamp)
    .bind(upgrades.reactor)
    .bind(upgrades.tools)
    .bind(now)
    .execute(db)
    .await?;
    Ok(())
}

/// Lance un minuteur.
pub async fn insert(db: &SqlitePool, guild: &str, user: &str, timer: &NewTimer, now: DbTime) -> Result<Timer> {
    let id = new_id();
    sqlx::query(
        r#"INSERT INTO "Timer" ("id", "guildId", "userId", "kind", "name", "seconds", "custom", "startedAt", "dueAt")
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
    )
    .bind(&id)
    .bind(guild)
    .bind(user)
    .bind(timer.kind.code())
    .bind(&timer.name)
    .bind(timer.duration.as_secs())
    .bind(timer.custom)
    .bind(now)
    .bind(DbTime(now.0 + timer.duration))
    .execute(db)
    .await?;
    get(db, guild, &id).await?.ok_or_else(|| anyhow::anyhow!("minuteur {id} introuvable juste après sa création"))
}

pub async fn get(db: &SqlitePool, guild: &str, id: &str) -> Result<Option<Timer>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {TIMER_COLUMNS} FROM "Timer" WHERE "guildId" = ? AND "id" = ?"#
    )))
    .bind(guild)
    .bind(id)
    .fetch_optional(db)
    .await?)
}

/// Minuteurs d'une personne : en cours (le plus proche d'abord), puis terminés (le plus récent d'abord).
pub async fn mine(db: &SqlitePool, guild: &str, user: &str) -> Result<Vec<Timer>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {TIMER_COLUMNS} FROM "Timer" WHERE "guildId" = ? AND "userId" = ?
           ORDER BY "notifiedAt" IS NOT NULL,
                    CASE WHEN "notifiedAt" IS NULL THEN "dueAt" END,
                    "dueAt" DESC, "id""#
    )))
    .bind(guild)
    .bind(user)
    .fetch_all(db)
    .await?)
}

/// Minuteurs en cours de tout le clan, le plus proche d'abord.
pub async fn clan(db: &SqlitePool, guild: &str) -> Result<Vec<Timer>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {TIMER_COLUMNS} FROM "Timer" WHERE "guildId" = ? AND "notifiedAt" IS NULL
           ORDER BY "dueAt", "id""#
    )))
    .bind(guild)
    .fetch_all(db)
    .await?)
}

/// Arrête (supprime) un minuteur de `user`. `None` s'il n'est pas à lui sur ce serveur.
pub async fn delete(db: &SqlitePool, guild: &str, user: &str, id: &str) -> Result<Option<Timer>> {
    let Some(timer) = get(db, guild, id).await?.filter(|t| t.user_id == user) else { return Ok(None) };
    sqlx::query(r#"DELETE FROM "Timer" WHERE "guildId" = ? AND "userId" = ? AND "id" = ?"#)
        .bind(guild)
        .bind(user)
        .bind(id)
        .execute(db)
        .await?;
    Ok(Some(timer))
}

/// Relance un minuteur de `user` pour `duration` à partir de `now` (tests).
#[cfg(test)]
pub async fn restart(
    db: &SqlitePool,
    guild: &str,
    user: &str,
    id: &str,
    duration: SignedDuration,
    now: DbTime,
) -> Result<Option<Timer>> {
    restart_as(db, guild, user, id, None, duration, now).await
}

/// Comme [`restart`], en renommant le minuteur si `name` est donné.
pub async fn restart_as(
    db: &SqlitePool,
    guild: &str,
    user: &str,
    id: &str,
    name: Option<&str>,
    duration: SignedDuration,
    now: DbTime,
) -> Result<Option<Timer>> {
    let done = sqlx::query(
        r#"UPDATE "Timer" SET "seconds" = ?, "startedAt" = ?, "dueAt" = ?, "notifiedAt" = NULL,
               "name" = COALESCE(?, "name")
           WHERE "guildId" = ? AND "userId" = ? AND "id" = ?"#,
    )
    .bind(duration.as_secs())
    .bind(now)
    .bind(DbTime(now.0 + duration))
    .bind(name)
    .bind(guild)
    .bind(user)
    .bind(id)
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Ok(None);
    }
    get(db, guild, id).await
}

/// Minuteurs échus sans message privé, tous serveurs (tâche de fond).
pub async fn due(db: &SqlitePool, now: DbTime) -> Result<Vec<Timer>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {TIMER_COLUMNS} FROM "Timer" WHERE "notifiedAt" IS NULL AND "dueAt" <= ? ORDER BY "dueAt""#
    )))
    .bind(now)
    .fetch_all(db)
    .await?)
}

/// Marque un minuteur échu comme terminé. `false` si c'est déjà fait (ou s'il a été relancé
/// entre-temps) : le message privé ne part qu'une fois.
pub async fn claim(db: &SqlitePool, guild: &str, id: &str, now: DbTime) -> Result<bool> {
    let done = sqlx::query(
        r#"UPDATE "Timer" SET "notifiedAt" = ?1
           WHERE "guildId" = ?2 AND "id" = ?3 AND "notifiedAt" IS NULL AND "dueAt" <= ?1"#,
    )
    .bind(now)
    .bind(guild)
    .bind(id)
    .execute(db)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Oublie les minuteurs terminés avant `before`, tous serveurs (tâche de fond).
pub async fn forget(db: &SqlitePool, before: DbTime) -> Result<u64> {
    let done = sqlx::query(r#"DELETE FROM "Timer" WHERE "notifiedAt" IS NOT NULL AND "notifiedAt" < ?"#)
        .bind(before)
        .execute(db)
        .await?;
    Ok(done.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::time::utc;

    async fn db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("minuteurs-test-{}", uuid::Uuid::new_v4()));
        (crate::db::open_main(&dir.join("bot.db")).await.unwrap(), dir)
    }

    fn new(kind: Kind, name: &str, minutes: i64) -> NewTimer {
        NewTimer { kind, name: name.to_owned(), duration: SignedDuration::from_mins(minutes), custom: false }
    }

    #[tokio::test]
    async fn settings_and_upgrades_are_kept_per_server_and_per_player() {
        let (db, dir) = db().await;
        assert_eq!(durations(&db, "g1").await.unwrap(), Durations::default());
        set_setting(&db, "g1", Setting::Culture, 50, "u9", utc(2026, 12, 5, 20, 0, 0)).await.unwrap();
        set_setting(&db, "g1", Setting::Culture, 45, "u9", utc(2026, 12, 5, 20, 1, 0)).await.unwrap();
        assert_eq!(durations(&db, "g1").await.unwrap().get(Setting::Culture), 45);
        assert_eq!(durations(&db, "g2").await.unwrap().get(Setting::Culture), 60, "autre serveur");

        assert_eq!(upgrades(&db, "g1", "u1").await.unwrap(), Upgrades::default());
        let mine = Upgrades { fan: true, uv_lamp: true, reactor: 3, tools: 2, ..Upgrades::default() };
        save_upgrades(&db, "g1", "u1", &mine, utc(2026, 12, 5, 20, 0, 0)).await.unwrap();
        assert_eq!(upgrades(&db, "g1", "u1").await.unwrap(), mine);
        assert_eq!(upgrades(&db, "g2", "u1").await.unwrap(), Upgrades::default(), "autre serveur");
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_timer_runs_ends_once_and_can_be_restarted() {
        let (db, dir) = db().await;
        let start = utc(2026, 12, 5, 20, 0, 0);
        let culture = insert(&db, "g1", "u1", &new(Kind::Culture, "Culture", 40), start).await.unwrap();
        let labo = insert(&db, "g1", "u1", &new(Kind::Labo, "Labo", 60), start).await.unwrap();
        insert(&db, "g2", "u1", &new(Kind::Labo, "Ailleurs", 1), start).await.unwrap();
        assert_eq!((culture.kind(), culture.due_at), (Kind::Culture, utc(2026, 12, 5, 20, 40, 0)));
        assert_eq!(
            clan(&db, "g1").await.unwrap().iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
            ["Culture", "Labo"]
        );

        // À 20 h 40, la culture est échue (sur g1) et l'autre serveur a son propre minuteur.
        let at = utc(2026, 12, 5, 20, 40, 0);
        let due_now: Vec<_> = due(&db, at).await.unwrap().into_iter().map(|t| t.name).collect();
        assert_eq!(due_now, ["Ailleurs", "Culture"]);
        assert!(claim(&db, "g1", &culture.id, at).await.unwrap());
        assert!(!claim(&db, "g1", &culture.id, at).await.unwrap(), "un seul message privé");
        assert!(!claim(&db, "g2", &labo.id, at).await.unwrap(), "borné au serveur");
        assert!(!claim(&db, "g1", &labo.id, at).await.unwrap(), "pas encore échu");

        // Mes minuteurs : en cours d'abord, puis terminés ; le tableau du clan ne montre que les en cours.
        let names: Vec<_> = mine(&db, "g1", "u1").await.unwrap().into_iter().map(|t| t.name).collect();
        assert_eq!(names, ["Labo", "Culture"]);
        assert_eq!(clan(&db, "g1").await.unwrap().len(), 1);

        // « Relancer » : seulement la personne, seulement sur ce serveur.
        let later = utc(2026, 12, 5, 21, 0, 0);
        let forty = SignedDuration::from_mins(40);
        assert_eq!(restart(&db, "g1", "u2", &culture.id, forty, later).await.unwrap(), None);
        assert_eq!(restart(&db, "g2", "u1", &culture.id, forty, later).await.unwrap(), None);
        let again = restart(&db, "g1", "u1", &culture.id, forty, later).await.unwrap().unwrap();
        assert_eq!((again.is_running(), again.due_at), (true, utc(2026, 12, 5, 21, 40, 0)));
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_player_stops_only_their_timers_and_old_ones_are_forgotten() {
        let (db, dir) = db().await;
        let start = utc(2026, 12, 5, 20, 0, 0);
        let timer = insert(&db, "g1", "u1", &new(Kind::Cargo, "Cargo", 30), start).await.unwrap();
        assert_eq!(delete(&db, "g1", "u2", &timer.id).await.unwrap(), None, "pas le sien");
        assert_eq!(delete(&db, "g2", "u1", &timer.id).await.unwrap(), None, "autre serveur");
        assert_eq!(delete(&db, "g1", "u1", &timer.id).await.unwrap().map(|t| t.name), Some("Cargo".to_owned()));
        assert_eq!(get(&db, "g1", &timer.id).await.unwrap(), None);

        let old = insert(&db, "g1", "u1", &new(Kind::Coffre, "Coffre", 1), start).await.unwrap();
        let running = insert(&db, "g1", "u1", &new(Kind::Coffre, "Long", 600), start).await.unwrap();
        claim(&db, "g1", &old.id, utc(2026, 12, 5, 20, 1, 0)).await.unwrap();
        assert_eq!(forget(&db, utc(2026, 12, 5, 20, 1, 0)).await.unwrap(), 0, "terminé à l'instant");
        assert_eq!(forget(&db, utc(2026, 12, 5, 20, 2, 0)).await.unwrap(), 1);
        assert!(get(&db, "g1", &running.id).await.unwrap().is_some(), "un minuteur en cours n'est jamais oublié");
        std::fs::remove_dir_all(dir).ok();
    }
}
