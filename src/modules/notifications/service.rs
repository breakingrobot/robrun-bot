//! Réglages des notifications en base : défauts du staff, choix et heures de
//! silence des membres. Tout est borné au serveur (`"guildId"`).

use super::{Delivery, Kind, QuietHours, Rules};
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;
use std::collections::HashMap;

/// Lignes (type, façon) : un code inconnu (type retiré) est ignoré.
fn by_kind(rows: Vec<(String, String)>) -> HashMap<Kind, Delivery> {
    rows.into_iter()
        .filter_map(|(kind, delivery)| Some((Kind::from_code(&kind)?, Delivery::from_code(&delivery)?)))
        .collect()
}

/// Défauts fixés par le staff.
pub async fn defaults(db: &SqlitePool, guild: &str) -> Result<HashMap<Kind, Delivery>> {
    let rows = sqlx::query_as(r#"SELECT "kind", "delivery" FROM "NotificationDefault" WHERE "guildId" = ?"#)
        .bind(guild)
        .fetch_all(db)
        .await?;
    Ok(by_kind(rows))
}

/// Fixe (ou, avec `None`, remet au défaut d'usine) le défaut d'un type.
pub async fn set_default(
    db: &SqlitePool,
    guild: &str,
    kind: Kind,
    delivery: Option<Delivery>,
    by: &str,
    now: DbTime,
) -> Result<()> {
    match delivery {
        Some(delivery) => {
            sqlx::query(
                r#"INSERT INTO "NotificationDefault" ("guildId", "kind", "delivery", "updatedById", "updatedAt")
                   VALUES (?, ?, ?, ?, ?)
                   ON CONFLICT ("guildId", "kind") DO UPDATE SET
                       "delivery" = excluded."delivery", "updatedById" = excluded."updatedById",
                       "updatedAt" = excluded."updatedAt""#,
            )
            .bind(guild)
            .bind(kind.code())
            .bind(delivery.code())
            .bind(by)
            .bind(now)
            .execute(db)
            .await?;
        }
        None => {
            sqlx::query(r#"DELETE FROM "NotificationDefault" WHERE "guildId" = ? AND "kind" = ?"#)
                .bind(guild)
                .bind(kind.code())
                .execute(db)
                .await?;
        }
    }
    Ok(())
}

/// Choix d'un membre, type par type (les types absents suivent le défaut).
pub async fn choices(db: &SqlitePool, guild: &str, user: &str) -> Result<HashMap<Kind, Delivery>> {
    let rows =
        sqlx::query_as(r#"SELECT "kind", "delivery" FROM "NotificationChoice" WHERE "guildId" = ? AND "userId" = ?"#)
            .bind(guild)
            .bind(user)
            .fetch_all(db)
            .await?;
    Ok(by_kind(rows))
}

/// Règle (ou, avec `None`, remet sur le défaut) le choix d'un membre pour un type.
pub async fn set_choice(
    db: &SqlitePool,
    guild: &str,
    user: &str,
    kind: Kind,
    delivery: Option<Delivery>,
    now: DbTime,
) -> Result<()> {
    match delivery {
        Some(delivery) => {
            sqlx::query(
                r#"INSERT INTO "NotificationChoice" ("guildId", "userId", "kind", "delivery", "updatedAt")
                   VALUES (?, ?, ?, ?, ?)
                   ON CONFLICT ("guildId", "userId", "kind") DO UPDATE SET
                       "delivery" = excluded."delivery", "updatedAt" = excluded."updatedAt""#,
            )
            .bind(guild)
            .bind(user)
            .bind(kind.code())
            .bind(delivery.code())
            .bind(now)
            .execute(db)
            .await?;
        }
        None => {
            sqlx::query(r#"DELETE FROM "NotificationChoice" WHERE "guildId" = ? AND "userId" = ? AND "kind" = ?"#)
                .bind(guild)
                .bind(user)
                .bind(kind.code())
                .execute(db)
                .await?;
        }
    }
    Ok(())
}

fn quiet_of((start, end): (i64, i64)) -> Option<QuietHours> {
    QuietHours::new(u16::try_from(start).ok()?, u16::try_from(end).ok()?)
}

/// Heures de silence d'un membre.
pub async fn quiet(db: &SqlitePool, guild: &str, user: &str) -> Result<Option<QuietHours>> {
    let row: Option<(i64, i64)> = sqlx::query_as(
        r#"SELECT "startMinute", "endMinute" FROM "NotificationQuiet" WHERE "guildId" = ? AND "userId" = ?"#,
    )
    .bind(guild)
    .bind(user)
    .fetch_optional(db)
    .await?;
    Ok(row.and_then(quiet_of))
}

/// Règle (ou, avec `None`, retire) les heures de silence d'un membre.
pub async fn set_quiet(db: &SqlitePool, guild: &str, user: &str, quiet: Option<QuietHours>, now: DbTime) -> Result<()> {
    match quiet {
        Some(quiet) => {
            sqlx::query(
                r#"INSERT INTO "NotificationQuiet" ("guildId", "userId", "startMinute", "endMinute", "updatedAt")
                   VALUES (?, ?, ?, ?, ?)
                   ON CONFLICT ("guildId", "userId") DO UPDATE SET
                       "startMinute" = excluded."startMinute", "endMinute" = excluded."endMinute",
                       "updatedAt" = excluded."updatedAt""#,
            )
            .bind(guild)
            .bind(user)
            .bind(i64::from(quiet.start))
            .bind(i64::from(quiet.end))
            .bind(now)
            .execute(db)
            .await?;
        }
        None => {
            sqlx::query(r#"DELETE FROM "NotificationQuiet" WHERE "guildId" = ? AND "userId" = ?"#)
                .bind(guild)
                .bind(user)
                .execute(db)
                .await?;
        }
    }
    Ok(())
}

/// Tout ce qu'il faut pour décider d'une notification `kind` sur un serveur.
pub async fn rules(db: &SqlitePool, guild: &str, kind: Kind) -> Result<Rules> {
    let default = defaults(db, guild).await?.remove(&kind);
    let choices: Vec<(String, String)> =
        sqlx::query_as(r#"SELECT "userId", "delivery" FROM "NotificationChoice" WHERE "guildId" = ? AND "kind" = ?"#)
            .bind(guild)
            .bind(kind.code())
            .fetch_all(db)
            .await?;
    let quiet: Vec<(String, i64, i64)> =
        sqlx::query_as(r#"SELECT "userId", "startMinute", "endMinute" FROM "NotificationQuiet" WHERE "guildId" = ?"#)
            .bind(guild)
            .fetch_all(db)
            .await?;
    Ok(Rules {
        default,
        choices: choices
            .into_iter()
            .filter_map(|(user, delivery)| Some((user, Delivery::from_code(&delivery)?)))
            .collect(),
        quiet: quiet.into_iter().filter_map(|(user, start, end)| Some((user, quiet_of((start, end))?))).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("notifications-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    fn now() -> DbTime {
        crate::util::time::utc(2026, 12, 5, 14, 0, 0)
    }

    #[tokio::test]
    async fn timer_and_mates_choices_are_read_back_for_their_kind_only() {
        let (db, dir) = temp_db().await;
        set_choice(&db, "g1", "u1", Kind::ProductionTimer, Some(Delivery::Off), now()).await.unwrap();
        set_choice(&db, "g1", "u2", Kind::MatesSearch, Some(Delivery::Dm), now()).await.unwrap();
        set_default(&db, "g1", Kind::MatesSearch, Some(Delivery::Off), "lead", now()).await.unwrap();
        let users = ["u1", "u2", "u3"].map(str::to_owned);

        let timers = rules(&db, "g1", Kind::ProductionTimer).await.unwrap();
        let timer = crate::modules::notifications::plan(Kind::ProductionTimer, &users, &timers, now(), false);
        assert_eq!(timer.dm, ["u2", "u3"], "u1 a coupé les minuteurs");

        let searches = rules(&db, "g1", Kind::MatesSearch).await.unwrap();
        let mates = crate::modules::notifications::plan(Kind::MatesSearch, &users, &searches, now(), true);
        assert_eq!((mates.dm, mates.mention), (vec!["u2".to_owned()], Vec::<String>::new()), "défaut du staff : rien");
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn defaults_choices_and_quiet_hours_are_kept_per_guild() {
        let (db, dir) = temp_db().await;
        set_default(&db, "g1", Kind::RaidAlert, Some(Delivery::Mention), "lead", now()).await.unwrap();
        set_default(&db, "g1", Kind::RaidAlert, Some(Delivery::Off), "lead", now()).await.unwrap();
        set_default(&db, "g2", Kind::TeamOnline, Some(Delivery::Off), "lead", now()).await.unwrap();
        assert_eq!(defaults(&db, "g1").await.unwrap(), HashMap::from([(Kind::RaidAlert, Delivery::Off)]));

        set_choice(&db, "g1", "u1", Kind::RaidAlert, Some(Delivery::Dm), now()).await.unwrap();
        set_choice(&db, "g1", "u1", Kind::TeamOnline, Some(Delivery::Mention), now()).await.unwrap();
        set_choice(&db, "g2", "u1", Kind::RaidAlert, Some(Delivery::Off), now()).await.unwrap();
        set_choice(&db, "g1", "u2", Kind::RaidAlert, Some(Delivery::Mention), now()).await.unwrap();
        let night = QuietHours::parse("23:00", "07:00").unwrap();
        set_quiet(&db, "g1", "u2", Some(night), now()).await.unwrap();
        set_quiet(&db, "g2", "u1", Some(night), now()).await.unwrap();

        assert_eq!(choices(&db, "g1", "u1").await.unwrap().len(), 2);
        assert_eq!(quiet(&db, "g1", "u2").await.unwrap(), Some(night));
        assert_eq!(quiet(&db, "g1", "u1").await.unwrap(), None, "le silence de g2 ne déborde pas");
        assert_eq!(
            rules(&db, "g1", Kind::RaidAlert).await.unwrap(),
            Rules {
                default: Some(Delivery::Off),
                choices: HashMap::from([("u1".to_owned(), Delivery::Dm), ("u2".to_owned(), Delivery::Mention)]),
                quiet: HashMap::from([("u2".to_owned(), night)]),
            }
        );

        // Retour au défaut, au défaut d'usine, plus de silence.
        set_choice(&db, "g1", "u1", Kind::RaidAlert, None, now()).await.unwrap();
        set_default(&db, "g1", Kind::RaidAlert, None, "lead", now()).await.unwrap();
        set_quiet(&db, "g1", "u2", None, now()).await.unwrap();
        assert_eq!(choices(&db, "g1", "u1").await.unwrap(), HashMap::from([(Kind::TeamOnline, Delivery::Mention)]));
        let rules = rules(&db, "g1", Kind::RaidAlert).await.unwrap();
        assert_eq!((rules.default, rules.quiet.len(), rules.choices.len()), (None, 0, 1));
        assert_eq!(defaults(&db, "g2").await.unwrap().len(), 1);
        std::fs::remove_dir_all(dir).ok();
    }
}
