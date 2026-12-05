//! Absences et assiduité des ops : chacun déclare ses absences (les ops de la
//! période le comptent absent d'office) ; les Lieutenants voient l'assiduité
//! et les absences de tout le clan (`op.assiduite`).

use super::{
    ApiError, ApiQuery, ApiResult, JsonBody, MemberRef, Members, Session, created, iso_db, json, membres, no_content,
    ops::french_day, require_member,
};
use crate::{
    context::Context,
    modules::{
        ops::{
            actions,
            service::{self, Absence},
        },
        permissions::{Perm, service as permissions},
    },
    util::time::DbTime,
};
use axum::extract::{Path, State};
use chrono::Duration;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

/// Période de l'assiduité par défaut, et au plus.
const ATTENDANCE_DAYS: i64 = 30;
const ATTENDANCE_MAX_DAYS: i64 = 180;

/// Une absence déclarée.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AbsenceView {
    pub id: String,
    pub member: MemberRef,
    /// Premier et dernier jour (`YYYY-MM-DD`, compris).
    pub starts_on: String,
    pub ends_on: String,
    #[schema(required = true)]
    pub reason: Option<String>,
}

fn view(absence: Absence, members: &Members<'_>) -> AbsenceView {
    AbsenceView {
        member: members.get(&absence.user_id),
        id: absence.id,
        starts_on: absence.starts_on.to_string(),
        ends_on: absence.ends_on.to_string(),
        reason: absence.reason,
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AbsencesResponse {
    /// En cours et à venir, la plus proche d'abord.
    pub items: Vec<AbsenceView>,
}

/// Mes absences en cours et à venir (`op.repondre`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/absences", tag = "ops", operation_id = "getMyAbsences",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Absences", body = AbsencesResponse),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn mine(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require(&guild, Perm::OpRepondre)?;
    let today = service::paris_day(DbTime::now());
    let list = service::absences(&ctx.db, &guild_id.to_string(), &session.viewer.id.to_string(), today).await?;
    let members = Members::new(&ctx, guild_id);
    Ok(json(&AbsencesResponse { items: list.into_iter().map(|a| view(a, &members)).collect() }))
}

/// Absence à déclarer.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AbsenceCreate {
    /// Premier jour `YYYY-MM-DD`.
    pub starts_on: String,
    /// Dernier jour `YYYY-MM-DD` ; absent : un seul jour. 60 jours au plus.
    pub ends_on: Option<String>,
    /// 100 caractères au plus, visible des Lieutenants.
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AbsenceCreated {
    pub absence: AbsenceView,
    /// Ops déjà prévues qui comptent désormais la personne absente.
    pub applied: u64,
}

/// Déclare une absence : les ops de la période où la personne n'a pas répondu
/// la comptent absente (`op.repondre`, membre du clan).
#[utoipa::path(
    post, path = "/api/guilds/{guild}/absences", tag = "ops", operation_id = "createAbsence",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = AbsenceCreate,
    responses(
        (status = 201, description = "Absence notée", body = AbsenceCreated),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 422, description = "Dates invalides, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn create(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(body): JsonBody<AbsenceCreate>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::OpRepondre)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let from = french_day(&body.starts_on)?;
    let until = body.ends_on.as_deref().map(str::trim).filter(|d| !d.is_empty()).map(french_day).transpose()?;
    let me = session.viewer.id.to_string();
    let (absence, applied) =
        actions::add_absence(&ctx, &guild_id.to_string(), &me, &from, until.as_deref(), body.reason.as_deref())
            .await?
            .map_err(ApiError::invalid)?;
    let members = Members::new(&ctx, guild_id);
    Ok(created(&AbsenceCreated { absence: view(absence, &members), applied }))
}

/// Retire une de mes absences : les ops de la période attendent à nouveau ma
/// réponse (`op.repondre`).
#[utoipa::path(
    delete, path = "/api/guilds/{guild}/absences/{absence}", tag = "ops", operation_id = "deleteAbsence",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("absence" = String, Path, description = "Identifiant de l'absence"),
    ),
    responses(
        (status = 204, description = "Absence retirée"),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Pas une de tes absences", body = super::ErrorBody),
    )
)]
pub async fn delete(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, absence)): Path<(String, String)>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::OpRepondre)?;
    let me = session.viewer.id.to_string();
    if actions::remove_absence(&ctx, &guild_id.to_string(), &me, absence.trim()).await? {
        Ok(no_content())
    } else {
        Err(ApiError::not_found("Cette absence n'existe pas, ou n'est pas à toi."))
    }
}

// ---------------------------------------------------------------------------
// Assiduité

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AttendanceQuery {
    /// Nombre de jours couverts, jusqu'à maintenant (1 à 180, 30 par défaut).
    jours: Option<String>,
}

/// Assiduité d'un membre sur la période.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AttendanceRow {
    pub member: MemberRef,
    pub present: u32,
    pub retard: u32,
    pub absent: u32,
    /// Ops de la période sans réponse.
    pub unanswered: u32,
    /// Part des ops où il est venu (présent ou en retard), en % ; `null` sans op.
    #[schema(required = true)]
    pub rate: Option<u8>,
}

/// Part (en %) des ops où le membre est venu.
fn rate(present: u32, retard: u32, ops: u32) -> Option<u8> {
    (ops > 0).then(|| u8::try_from((u64::from(present + retard) * 100 / u64::from(ops)).min(100)).unwrap_or(100))
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AttendanceResponse {
    pub from: String,
    pub to: String,
    pub days: i64,
    /// Ops closes de la période, annulées exclues.
    pub ops: u32,
    /// Membres du clan et toute personne qui a répondu, par nom.
    pub rows: Vec<AttendanceRow>,
    /// Absences en cours et à venir de tout le clan.
    pub absences: Vec<AbsenceView>,
}

/// Assiduité aux ops closes de la période et absences de tout le clan (`op.assiduite`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/ops/assiduite", tag = "ops", operation_id = "getOpsAttendance",
    params(("guild" = String, Path, description = "Identifiant du serveur"), AttendanceQuery),
    responses(
        (status = 200, description = "Assiduité", body = AttendanceResponse),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 422, description = "Période invalide", body = super::ErrorBody),
    )
)]
pub async fn attendance(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    ApiQuery(query): ApiQuery<AttendanceQuery>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::OpAssiduite)?;
    let days = match query.jours.as_deref() {
        None => ATTENDANCE_DAYS,
        Some(raw) => raw
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|days| (1..=ATTENDANCE_MAX_DAYS).contains(days))
            .ok_or_else(|| ApiError::invalid(format!("Période invalide : de 1 à {ATTENDANCE_MAX_DAYS} jours.")))?,
    };
    let gid = guild_id.to_string();
    let to = DbTime::now();
    let from = DbTime(to.0 - Duration::days(days));
    let (ops, tallies) = service::attendance(&ctx.db, &gid, from).await?;
    let roles = permissions::roles(&ctx.db, &gid).await?;
    let mut ids = membres::clan_members(&ctx, guild_id, &roles);
    ids.extend(tallies.keys().cloned());
    let members = Members::new(&ctx, guild_id);
    let mut rows: Vec<AttendanceRow> = ids
        .into_iter()
        .map(|user| {
            let tally = tallies.get(&user).cloned().unwrap_or_default();
            let answered = tally.present + tally.retard + tally.absent;
            AttendanceRow {
                member: members.get(&user),
                rate: rate(tally.present, tally.retard, ops),
                unanswered: ops.saturating_sub(answered),
                present: tally.present,
                retard: tally.retard,
                absent: tally.absent,
            }
        })
        .collect();
    rows.sort_by_cached_key(|row| (row.member.name.to_lowercase(), row.member.id.clone()));
    let absences = service::all_absences(&ctx.db, &gid, service::paris_day(to))
        .await?
        .into_iter()
        .map(|a| view(a, &members))
        .collect();
    Ok(json(&AttendanceResponse { from: iso_db(from), to: iso_db(to), days, ops, rows, absences }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rate_counts_late_arrivals_as_coming() {
        assert_eq!(rate(0, 0, 0), None);
        assert_eq!(rate(2, 1, 4), Some(75));
        assert_eq!(rate(1, 0, 3), Some(33));
        assert_eq!(rate(5, 0, 4), Some(100));
    }
}
