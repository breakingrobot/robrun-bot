use anyhow::{Context as _, Result};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions, SqliteSynchronous};
use std::{path::Path, str::FromStr as _, time::Duration};

/// Ouvre une base SQLite en WAL (lectures concurrentes pendant les écritures),
/// clés étrangères actives pour les suppressions en cascade.
pub async fn open(path: &Path, max_connections: u32) -> Result<SqlitePool> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        tokio::fs::create_dir_all(parent).await.with_context(|| format!("création du dossier {}", parent.display()))?;
    }

    let options = SqliteConnectOptions::from_str(&format!("sqlite://{}", path.display()))?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(10))
        // Bases de quelques Mo : 1 Mo de cache de pages par connexion suffit
        // (2 Mo par défaut), et moins de requêtes préparées gardées en mémoire.
        .pragma("cache_size", "-1024")
        .statement_cache_capacity(32);

    SqlitePoolOptions::new()
        .max_connections(max_connections)
        // Connexions inutilisées refermées : leur cache est rendu au système.
        .min_connections(1)
        .idle_timeout(Duration::from_secs(5 * 60))
        .connect_with(options)
        .await
        .with_context(|| format!("ouverture de la base {}", path.display()))
}

pub async fn open_main(path: &Path) -> Result<SqlitePool> {
    let pool = open(path, 3).await?;
    sqlx::migrate!("./migrations").run(&pool).await.context("migrations de la base principale")?;
    Ok(pool)
}

/// Une violation de contrainte d'unicité est souvent un cas métier normal
/// (nom d'équipe déjà pris) : l'appelant formule alors le message.
pub fn is_unique_violation(error: &sqlx::Error) -> bool {
    matches!(error, sqlx::Error::Database(db) if db.is_unique_violation())
}

pub fn is_foreign_key_violation(error: &sqlx::Error) -> bool {
    matches!(error, sqlx::Error::Database(db) if db.is_foreign_key_violation())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn migrations_apply_on_an_empty_base() {
        let dir = std::env::temp_dir().join(format!("bot-test-{}", uuid::Uuid::new_v4()));
        let db = open_main(&dir.join("bot.db")).await.unwrap();
        let (count,): (i64,) = sqlx::query_as(r#"SELECT COUNT(*) FROM "AuditLog""#).fetch_one(&db).await.unwrap();
        assert_eq!(count, 0);
        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
