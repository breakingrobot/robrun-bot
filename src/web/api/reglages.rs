//! Réglages tenus par les modules : état de la configuration. Les structures
//! des modules ont la même forme JSON que celles de la spécification : la
//! conversion passe par serde.

use super::{ApiResult, ErrorBody, Session, json, openapi};
use crate::context::Context;
use axum::extract::{Path, State};
use serde::{Serialize, de::DeserializeOwned};

/// Même forme JSON des deux côtés : passage par `serde_json::Value`.
fn convert<A: Serialize, B: DeserializeOwned>(value: &A) -> anyhow::Result<B> {
    Ok(serde_json::from_value(serde_json::to_value(value)?)?)
}

#[utoipa::path(
    get, path = "/api/guilds/{guild}/config", tag = "reglages", operation_id = "getConfigStatus",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "État des modules", body = openapi::ConfigStatus),
        (status = 401, description = "Pas connecté", body = ErrorBody),
        (status = 403, description = "Réservé à « Gérer le serveur »", body = ErrorBody),
    )
)]
pub async fn config_get(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require_admin(&guild)?;
    let status = crate::modules::status::config_status(&ctx, guild_id).await?;
    Ok(json(&convert::<_, openapi::ConfigStatus>(&status)?))
}
