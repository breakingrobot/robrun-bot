//! Vocaux en base : réglages (salon d'entrée, catégorie) et vocaux créés.

use super::decide::{Room, empty_rooms};
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

/// Réglages des vocaux à la demande d'un serveur.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VoiceConfig {
    pub hub_channel_id: Option<String>,
    pub category_id: Option<String>,
}

pub async fn config(db: &SqlitePool, guild: &str) -> Result<VoiceConfig> {
    let row: Option<(Option<String>, Option<String>)> =
        sqlx::query_as(r#"SELECT "hubChannelId", "categoryId" FROM "VoiceConfig" WHERE "guildId" = ?"#)
            .bind(guild)
            .fetch_optional(db)
            .await?;
    let (hub_channel_id, category_id) = row.unwrap_or_default();
    Ok(VoiceConfig { hub_channel_id, category_id })
}

pub async fn set_config(db: &SqlitePool, guild: &str, config: &VoiceConfig) -> Result<()> {
    sqlx::query(
        r#"INSERT INTO "VoiceConfig" ("guildId", "hubChannelId", "categoryId", "updatedAt") VALUES (?, ?, ?, ?)
           ON CONFLICT ("guildId") DO UPDATE SET "hubChannelId" = excluded."hubChannelId",
               "categoryId" = excluded."categoryId", "updatedAt" = excluded."updatedAt""#,
    )
    .bind(guild)
    .bind(&config.hub_channel_id)
    .bind(&config.category_id)
    .bind(DbTime::now())
    .execute(db)
    .await?;
    Ok(())
}

/// Enregistre un vocal créé par le bot.
pub async fn add_room(db: &SqlitePool, guild: &str, channel: &str, owner: &str, now: DbTime) -> Result<()> {
    sqlx::query(
        r#"INSERT INTO "VoiceRoom" ("channelId", "guildId", "ownerId", "createdAt") VALUES (?, ?, ?, ?)
           ON CONFLICT ("channelId") DO NOTHING"#,
    )
    .bind(channel)
    .bind(guild)
    .bind(owner)
    .bind(now)
    .execute(db)
    .await?;
    Ok(())
}

/// Oublie un vocal (supprimé, ou disparu de Discord).
/// Vocaux ouverts pour `owner` sur ce serveur, du plus récent au plus ancien.
pub async fn rooms_of(db: &SqlitePool, guild: &str, owner: &str) -> Result<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"SELECT "channelId" FROM "VoiceRoom" WHERE "guildId" = ? AND "ownerId" = ?
           ORDER BY "createdAt" DESC, "channelId""#,
    )
    .bind(guild)
    .bind(owner)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(channel,)| channel).collect())
}

pub async fn remove_room(db: &SqlitePool, guild: &str, channel: &str) -> Result<bool> {
    let removed = sqlx::query(r#"DELETE FROM "VoiceRoom" WHERE "guildId" = ? AND "channelId" = ?"#)
        .bind(guild)
        .bind(channel)
        .execute(db)
        .await?
        .rows_affected();
    Ok(removed > 0)
}

/// Vocaux du serveur (salon, date de création), les plus anciens d'abord.
pub async fn rooms(db: &SqlitePool, guild: &str) -> Result<Vec<(String, DbTime)>> {
    Ok(sqlx::query_as(
        r#"SELECT "channelId", "createdAt" FROM "VoiceRoom" WHERE "guildId" = ? ORDER BY "createdAt", "channelId""#,
    )
    .bind(guild)
    .fetch_all(db)
    .await?)
}

/// Serveurs qui ont des vocaux enregistrés, tous confondus (balayage périodique).
pub async fn guilds_with_rooms(db: &SqlitePool) -> Result<Vec<String>> {
    let rows: Vec<(String,)> =
        sqlx::query_as(r#"SELECT DISTINCT "guildId" FROM "VoiceRoom" ORDER BY "guildId""#).fetch_all(db).await?;
    Ok(rows.into_iter().map(|(guild,)| guild).collect())
}

/// Résultat d'un balayage des vocaux d'un serveur.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sweep {
    /// Vocaux vides à supprimer sur Discord.
    pub delete: Vec<String>,
    /// Vocaux qui n'existent plus sur Discord : déjà oubliés en base.
    pub forgotten: Vec<String>,
}

/// Balaye les vocaux d'un serveur. `occupants` donne le nombre de personnes
/// dans un salon, `None` s'il n'existe plus : ceux-là sont oubliés tout de
/// suite. Les vocaux vides sont rendus pour suppression ; à l'appelant de les
/// retirer de la base une fois supprimés sur Discord.
pub async fn sweep(
    db: &SqlitePool,
    guild: &str,
    occupants: impl Fn(&str) -> Option<usize>,
    now: DbTime,
) -> Result<Sweep> {
    let mut known = Vec::new();
    let mut result = Sweep::default();
    for (channel_id, created_at) in rooms(db, guild).await? {
        match occupants(&channel_id) {
            Some(occupants) => known.push(Room { channel_id, occupants, created_at }),
            None => {
                remove_room(db, guild, &channel_id).await?;
                result.forgotten.push(channel_id);
            }
        }
    }
    result.delete = empty_rooms(&known, now);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("vocaux-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    fn at(minute: i8) -> DbTime {
        crate::util::time::utc(2026, 12, 4, 21, minute, 0)
    }

    #[tokio::test]
    async fn the_config_is_kept_per_guild() {
        let (db, dir) = temp_db().await;
        assert_eq!(config(&db, "g1").await.unwrap(), VoiceConfig::default());
        let set = VoiceConfig { hub_channel_id: Some("hub".into()), category_id: Some("cat".into()) };
        set_config(&db, "g1", &set).await.unwrap();
        assert_eq!(config(&db, "g1").await.unwrap(), set);
        assert_eq!(config(&db, "g2").await.unwrap(), VoiceConfig::default());
        set_config(&db, "g1", &VoiceConfig { hub_channel_id: None, ..set }).await.unwrap();
        assert_eq!(config(&db, "g1").await.unwrap().hub_channel_id, None);
        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn the_sweep_finds_empty_rooms_and_forgets_vanished_ones() {
        let (db, dir) = temp_db().await;
        add_room(&db, "g1", "vide", "u1", at(0)).await.unwrap();
        add_room(&db, "g1", "occupe", "u2", at(1)).await.unwrap();
        add_room(&db, "g1", "disparu", "u3", at(2)).await.unwrap();
        add_room(&db, "g1", "neuf", "u4", at(10)).await.unwrap();
        add_room(&db, "g2", "ailleurs", "u5", at(0)).await.unwrap();
        assert_eq!(guilds_with_rooms(&db).await.unwrap(), ["g1", "g2"]);
        // Vocaux d'une personne, par serveur : elle retourne dans le sien plutôt que d'en ouvrir un autre.
        add_room(&db, "g1", "second", "u1", at(3)).await.unwrap();
        assert_eq!(rooms_of(&db, "g1", "u1").await.unwrap(), ["second", "vide"]);
        assert!(rooms_of(&db, "g2", "u1").await.unwrap().is_empty());
        assert!(remove_room(&db, "g1", "second").await.unwrap());

        // Au redémarrage, le cache dit qui est où.
        let occupants = |channel: &str| match channel {
            "vide" | "neuf" | "ailleurs" => Some(0),
            "occupe" => Some(3),
            _ => None,
        };
        let swept = sweep(&db, "g1", occupants, DbTime(at(10).0 + jiff::SignedDuration::from_secs(5))).await.unwrap();
        // Le vocal tout juste créé attend encore son propriétaire.
        assert_eq!(swept, Sweep { delete: vec!["vide".into()], forgotten: vec!["disparu".into()] });
        let left: Vec<String> = rooms(&db, "g1").await.unwrap().into_iter().map(|(c, _)| c).collect();
        assert_eq!(left, ["vide", "occupe", "neuf"]);

        // Une fois supprimé sur Discord, le vocal est oublié ; l'autre serveur n'est pas touché.
        assert!(remove_room(&db, "g1", "vide").await.unwrap());
        assert!(!remove_room(&db, "g1", "ailleurs").await.unwrap());
        assert_eq!(rooms(&db, "g2").await.unwrap().len(), 1);

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
