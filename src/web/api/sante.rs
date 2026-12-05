//! Page « Santé » (« Gérer le serveur ») : connexion à Discord, processus,
//! base, version et derniers avertissements ou erreurs du journal.

use super::{Access, ApiResult, Session, iso, json};
use crate::context::{Context, Ctx};
use axum::extract::{Path, State};
use serde::Serialize;
use twilight_model::id::{Id, marker::GuildMarker};
use utoipa::ToSchema;

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = HealthShard)]
pub struct ShardInfo {
    pub id: u32,
    pub connected: bool,
    #[schema(required = true)]
    pub latency_ms: Option<u64>,
    /// Dernier événement reçu.
    pub seen_at: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = HealthLogEvent)]
pub struct LogInfo {
    pub at: String,
    #[schema(value_type = super::openapi::HealthLevel)]
    pub level: &'static str,
    pub target: String,
    pub message: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GuildHealth {
    pub version: String,
    /// Commit compilé (`GIT_COMMIT` à la compilation), `null` s'il n'est pas connu.
    #[schema(required = true)]
    pub commit: Option<String>,
    pub started_at: String,
    pub uptime_seconds: u64,
    /// Taille de la base principale (journal WAL compris), `null` si illisible.
    #[schema(required = true)]
    pub database_bytes: Option<u64>,
    /// *Message Content Intent* actif (commandes `!r`, `!close`… dans les fils des tickets).
    pub message_content: bool,
    pub shards: Vec<ShardInfo>,
    /// Vue globale : erreurs de tous les serveurs et sans serveur (administrateur partout).
    pub global: bool,
    /// Derniers avertissements et erreurs, du plus récent au plus ancien.
    pub errors: Vec<LogInfo>,
}

/// Vue globale : « Gérer le serveur » sur chacun des serveurs du bot.
pub fn global_view(bot_guilds: &[Id<GuildMarker>], access: &Access) -> bool {
    !bot_guilds.is_empty() && bot_guilds.iter().all(|id| access.is_admin(*id))
}

async fn database_bytes(ctx: &Ctx) -> Option<u64> {
    let path = &ctx.config.database_path;
    let main = tokio::fs::metadata(path).await.ok()?.len();
    let mut wal = path.clone().into_os_string();
    wal.push("-wal");
    let wal = tokio::fs::metadata(&wal).await.map_or(0, |m| m.len());
    Some(main + wal)
}

/// Santé du bot vue depuis un serveur (« Gérer le serveur »).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/health", tag = "reglages", operation_id = "getGuildHealth",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Santé", body = GuildHealth),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Réservé à « Gérer le serveur »", body = super::ErrorBody),
    )
)]
pub async fn health(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require_admin(&guild)?;
    let gid = guild_id.to_string();
    let bot_guilds: Vec<Id<GuildMarker>> =
        ctx.cache.iter().guilds().map(|g| g.id()).filter(|id| ctx.config.is_guild_allowed(*id)).collect();
    let global = global_view(&bot_guilds, &session.access);
    Ok(json(&GuildHealth {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        commit: option_env!("GIT_COMMIT").filter(|c| !c.is_empty()).map(|c| c.chars().take(12).collect()),
        started_at: iso(ctx.health.started_at),
        uptime_seconds: ctx.health.uptime_secs(),
        database_bytes: database_bytes(&ctx).await,
        message_content: ctx.message_content,
        shards: ctx
            .health
            .shards()
            .into_iter()
            .map(|s| ShardInfo { id: s.id, connected: s.connected, latency_ms: s.latency_ms, seen_at: iso(s.seen_at) })
            .collect(),
        global,
        errors: ctx
            .health
            .errors
            .for_guild(&gid, global)
            .into_iter()
            .map(|e| LogInfo { at: iso(e.at), level: e.level, target: e.target, message: e.message })
            .collect(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        modules::permissions::{Grants, Holder, Roles},
        web::GuildAccess,
    };
    use std::collections::HashMap;

    #[test]
    fn global_view_needs_admin_everywhere() {
        let guild = |id: u64, admin: bool| {
            let grants = Grants::from_parts(
                Roles::default(),
                HashMap::new(),
                Holder { roles: Vec::new(), manage_guild: admin, manage_messages: false },
            );
            GuildAccess::new(Id::new(id), id.to_string(), grants, admin)
        };
        let access = Access { tickets: false, guilds: vec![guild(1, true), guild(2, false)] };
        assert!(!global_view(&[Id::new(1), Id::new(2)], &access));
        assert!(global_view(&[Id::new(1)], &access));
        assert!(!global_view(&[Id::new(1), Id::new(3)], &access), "serveur du bot dont la personne n'est pas membre");
        assert!(!global_view(&[], &access));
    }
}
