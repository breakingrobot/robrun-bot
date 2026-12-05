//! Districts nommés : référentiel du serveur (lecture pour les formulaires de
//! base et de cible), corrections et retraits par le staff (`raid.districts`).
//!
//! Mêmes parcours que `/raid district` (`modules::raid::actions`) : une
//! correction remet à jour le panneau d'alerte et les fiches des cibles, et se
//! journalise.

use super::{
    ApiError, ApiResult, JsonBody, MemberRef, Members, Session, clan::record, json, no_content, require_member,
};
use crate::{
    context::Context,
    modules::{
        audit::{Action, Entry},
        permissions::Perm,
        raid::{
            actions,
            districts::{Named, service},
            views,
        },
    },
};
use axum::{
    Router,
    extract::{Path, State},
    routing::{get, put},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub fn routes() -> Router<Context> {
    Router::new()
        .route("/guilds/{guild}/raid/districts", get(list))
        .route("/guilds/{guild}/raid/districts/{district}", put(correct).delete(remove))
}

/// District nommé : nom et niveau tels qu'affichés en jeu.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DistrictView {
    pub id: String,
    pub name: String,
    /// 1 à 3 (T1 à T3).
    pub tier: i64,
    /// « Fall Rock T2 ».
    pub label: String,
}

impl From<&Named> for DistrictView {
    fn from(district: &Named) -> Self {
        Self { id: district.id.clone(), name: district.name.clone(), tier: district.tier, label: district.label() }
    }
}

/// District du référentiel avec ce qui s'en sert.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DistrictEntry {
    pub id: String,
    pub name: String,
    pub tier: i64,
    pub label: String,
    /// Bases d'équipe (tous cycles) placées dans ce district.
    pub bases: i64,
    /// Cibles placées dans ce district ; `null` sans `cible.voir`.
    #[schema(required = true)]
    pub cibles: Option<i64>,
    /// Premier déclarant, qui a fixé le niveau ; pour le staff (`raid.districts`) seulement.
    #[schema(required = true)]
    pub created_by: Option<MemberRef>,
}

/// Référentiel des districts du serveur.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DistrictList {
    /// Par nom.
    pub districts: Vec<DistrictEntry>,
    /// `raid.districts` : corriger, fusionner, retirer.
    pub can_manage: bool,
}

/// Districts du serveur (`raid.alerter` ou `cible.voir` : pour saisir une base ou une cible).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/raid/districts", tag = "raid", operation_id = "getDistricts",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Référentiel des districts", body = DistrictList),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn list(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require(&guild, Perm::RaidAlerter).or_else(|_| session.require(&guild, Perm::CibleVoir))?;
    let (sees_cibles, can_manage) =
        (session.can(guild_id, Perm::CibleVoir), session.can(guild_id, Perm::RaidDistricts));
    let members = Members::new(&ctx, guild_id);
    let districts = service::list(&ctx.db, &guild_id.to_string())
        .await?
        .into_iter()
        .map(|entry| DistrictEntry {
            label: entry.district.label(),
            id: entry.district.id,
            name: entry.district.name,
            tier: entry.district.tier,
            bases: entry.bases,
            cibles: sees_cibles.then_some(entry.cibles),
            created_by: can_manage.then(|| members.get(&entry.created_by)),
        })
        .collect();
    Ok(json(&DistrictList { districts, can_manage }))
}

/// Correction d'un district.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DistrictInput {
    /// Nom tel qu'affiché en jeu (40 caractères au plus, niveau en fin de nom possible) ; celui d'un autre
    /// district les fusionne.
    pub name: String,
    /// 1 à 3 (T1 à T3). Absent : le niveau ne change pas (en fusion, celui du district gardé).
    #[serde(default)]
    pub tier: Option<i64>,
}

/// District après correction.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DistrictCorrection {
    pub district: DistrictView,
    /// Le nom était celui d'un autre district : bases et cibles y sont passées, le doublon a disparu.
    pub merged: bool,
    /// Faux si rien ne changeait (ni écriture ni journal).
    pub changed: bool,
}

/// Corrige le nom et le niveau d'un district (`raid.districts`).
#[utoipa::path(
    put, path = "/api/guilds/{guild}/raid/districts/{district}", tag = "raid", operation_id = "correctDistrict",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("district" = String, Path, description = "Identifiant du district"),
    ),
    request_body = DistrictInput,
    responses(
        (status = 200, description = "District corrigé (ou fusionné)", body = DistrictCorrection),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "District inconnu sur ce serveur", body = super::ErrorBody),
        (status = 422, description = "Nom ou niveau invalide, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn correct(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, district)): Path<(String, String)>,
    JsonBody(body): JsonBody<DistrictInput>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::RaidDistricts)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let gid = guild_id.to_string();
    let Some(before) = service::get(&ctx.db, &gid, district.trim()).await? else {
        return Err(ApiError::not_found(actions::NO_DISTRICT));
    };
    let me = session.viewer.id.to_string();
    let corrected = actions::correct_district(&ctx, &gid, &before.id, (Some(&body.name), body.tier), &me)
        .await?
        .map_err(ApiError::invalid)?;
    let (district, merged) = match &corrected {
        service::Corrected::Unchanged(district) => {
            return Ok(json(&DistrictCorrection { district: district.into(), merged: false, changed: false }));
        }
        service::Corrected::Updated(district) => (district, false),
        service::Corrected::Merged { into, .. } => (into, true),
        service::Corrected::NotFound => return Err(ApiError::not_found(actions::NO_DISTRICT)),
    };
    let journal = views::journal_district(&corrected, &before.label());
    record(&ctx, &session, guild_id, Entry::new(Action::RaidDistrict, None, journal)).await;
    Ok(json(&DistrictCorrection { district: district.into(), merged, changed: true }))
}

/// Retire un district que plus aucune base ni cible n'utilise (`raid.districts`).
#[utoipa::path(
    delete, path = "/api/guilds/{guild}/raid/districts/{district}", tag = "raid", operation_id = "removeDistrict",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("district" = String, Path, description = "Identifiant du district"),
    ),
    responses(
        (status = 204, description = "District retiré"),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "District inconnu sur ce serveur", body = super::ErrorBody),
        (status = 409, description = "District encore utilisé par une base ou une cible", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn remove(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, district)): Path<(String, String)>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::RaidDistricts)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    match actions::remove_district(&ctx, &guild_id.to_string(), district.trim()).await? {
        Ok(removed) => {
            let entry = Entry::new(Action::RaidDistrictRemove, None, format!("**{}**", removed.label()));
            record(&ctx, &session, guild_id, entry).await;
            Ok(no_content())
        }
        Err(message) if message == actions::NO_DISTRICT => Err(ApiError::not_found(message)),
        Err(message) => Err(ApiError::new(axum::http::StatusCode::CONFLICT, message)),
    }
}
