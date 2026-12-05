//! Activité du clan : carte de chaleur des heures de connexion (jour de la
//! semaine × heure de Paris), tirée des sessions de jeu Steam.

use super::{ApiError, ApiQuery, ApiResult, Session, clan::Sight, iso_db, json, membres};
use crate::{
    context::Context,
    modules::{permissions::Perm, steam::stats},
    util::time::DbTime,
};
use axum::extract::{Path, State};
use chrono::Duration;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use utoipa::{IntoParams, ToSchema};

/// Période par défaut de la carte de chaleur, en jours.
pub const HEATMAP_DAYS: i64 = 28;
/// Période la plus longue qu'on peut demander.
pub const HEATMAP_MAX_DAYS: i64 = 90;

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct HeatmapQuery {
    /// Nombre de jours couverts, jusqu'à maintenant (1 à 90, 28 par défaut).
    jours: Option<String>,
}

/// Case de la carte : un jour de la semaine à une heure de Paris.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HeatCell {
    /// Lundi = 0, dimanche = 6.
    pub weekday: u8,
    /// Heure de Paris, 0 à 23.
    pub hour: u8,
    /// Temps de jeu cumulé des membres dans cette case sur la période, en secondes.
    pub seconds: i64,
    /// Membres différents vus en jeu dans cette case sur la période.
    pub players: i64,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HeatmapResponse {
    /// Début et fin de la période (ISO 8601 UTC).
    pub from: String,
    pub to: String,
    pub days: i64,
    /// Les 168 cases de la semaine, lundi 0 h d'abord.
    pub cells: Vec<HeatCell>,
}

/// Carte de chaleur des heures de connexion du clan (`steam.voir`). Les comptes
/// masqués n'y comptent que pour le staff (`membre.fiche`) et pour eux-mêmes.
#[utoipa::path(
    get, path = "/api/guilds/{guild}/carte-chaleur", tag = "membres", operation_id = "getHeatmap",
    params(("guild" = String, Path, description = "Identifiant du serveur"), HeatmapQuery),
    responses(
        (status = 200, description = "Carte de chaleur", body = HeatmapResponse),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 422, description = "Période invalide", body = super::ErrorBody),
    )
)]
pub async fn heatmap(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    ApiQuery(query): ApiQuery<HeatmapQuery>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::SteamVoir)?;
    let days = match query.jours.as_deref() {
        None => HEATMAP_DAYS,
        Some(raw) => raw
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|days| (1..=HEATMAP_MAX_DAYS).contains(days))
            .ok_or_else(|| ApiError::invalid(format!("Période invalide : de 1 à {HEATMAP_MAX_DAYS} jours.")))?,
    };
    let gid = guild_id.to_string();
    let sight = Sight::of(&session, guild_id);
    let skip: HashSet<String> = membres::roster(&ctx, &gid)
        .await?
        .into_values()
        .filter(|p| !sight.sees(&p.link))
        .map(|p| p.link.user_id)
        .collect();
    let to = DbTime::now();
    let from = DbTime(to.0 - Duration::days(days));
    let cells = stats::heatmap(&ctx.db, &gid, from, to, &skip)
        .await?
        .into_iter()
        .map(|c| HeatCell { weekday: c.weekday, hour: c.hour, seconds: c.seconds, players: c.players })
        .collect();
    Ok(json(&HeatmapResponse { from: iso_db(from), to: iso_db(to), days, cells }))
}
