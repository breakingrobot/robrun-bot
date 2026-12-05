//! Cibles de raid : galerie (cibles et captures), correction d'une fiche,
//! statut, intérêt, conversion en op, export.
//!
//! Mêmes parcours que `/cible` (`modules::cibles::actions`) : fiche du forum,
//! panneau et direct suivent pareil ; correction, statut, conversion et export
//! sont journalisés (données sensibles).

use super::{
    ApiError, ApiResult, JsonBody, MemberRef, Members, Session, clan::record, created, districts::DistrictView, iso_db,
    json, require_member,
};
use crate::{
    context::{Context, Ctx},
    modules::{
        audit::{Action, Entry},
        cibles::{
            CLOSED, Form, NOT_EDITOR, Status, actions, may_edit, parse_form, publish,
            service::{self, Listed},
            views,
        },
        ops,
        permissions::Perm,
        raid::districts,
    },
    util::time::DbTime,
};
use axum::{
    extract::{Path, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response as HttpResponse},
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use twilight_model::id::{Id, marker::GuildMarker};
use utoipa::ToSchema;

/// Cibles montrées par la galerie (les plus récentes au-delà sont dans l'export).
const GALLERY_LIMIT: i64 = 200;
/// Lignes de l'export.
const EXPORT_LIMIT: i64 = 5000;

/// Statut d'une cible.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CibleStatus {
    Reperee,
    Planifiee,
    Raidee,
    Vide,
}

impl From<Status> for CibleStatus {
    fn from(status: Status) -> Self {
        match status {
            Status::Reperee => Self::Reperee,
            Status::Planifiee => Self::Planifiee,
            Status::Raidee => Self::Raidee,
            Status::Vide => Self::Vide,
        }
    }
}

impl From<CibleStatus> for Status {
    fn from(status: CibleStatus) -> Self {
        match status {
            CibleStatus::Reperee => Self::Reperee,
            CibleStatus::Planifiee => Self::Planifiee,
            CibleStatus::Raidee => Self::Raidee,
            CibleStatus::Vide => Self::Vide,
        }
    }
}

/// Une cible de la galerie.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CibleView {
    pub id: String,
    pub name: String,
    /// District nommé ; `null` pour une cible repérée avant les districts nommés (voir `label`).
    #[schema(required = true)]
    pub district: Option<DistrictView>,
    pub colony: i64,
    #[schema(required = true)]
    pub clan: Option<String>,
    #[schema(required = true)]
    pub notes: Option<String>,
    /// « Fall Rock T2 · colonie 12 » (« District 3 · colonie 12 » pour une ancienne cible).
    pub label: String,
    pub status: CibleStatus,
    /// Serveur de jeu du cycle où la base a été repérée.
    #[schema(required = true)]
    pub server_id: Option<String>,
    /// Positions des captures (1 à 4), à lire sur `…/captures/{position}`.
    pub captures: Vec<i64>,
    pub votes: i64,
    /// La personne connectée est intéressée.
    pub mine: bool,
    /// Op née de la cible.
    #[schema(required = true)]
    pub op_id: Option<String>,
    /// Fiche dans le forum Discord.
    #[schema(required = true)]
    pub thread_url: Option<String>,
    pub created_by: MemberRef,
    pub created_at: String,
    pub updated_by: MemberRef,
    pub updated_at: String,
    /// Close au wipe : lecture seule.
    #[schema(required = true)]
    pub closed_at: Option<String>,
    /// La personne connectée peut corriger la fiche et son statut : du clan, et auteur ou `cible.gerer`.
    pub can_edit: bool,
}

/// Galerie des cibles d'un serveur.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CiblesBoard {
    /// Ouvertes d'abord, puis les plus soutenues, la plus récente d'abord.
    pub cibles: Vec<CibleView>,
    /// `cible.gerer` : toute cible, export.
    pub can_manage: bool,
    /// `op.creer` (et du clan) : convertir une cible en op.
    pub can_create_op: bool,
}

/// Ce qu'il faut pour dessiner les cibles d'un serveur.
struct Viewer<'a> {
    members: Members<'a>,
    me: String,
    manager: bool,
    /// Du clan, d'après ses rôles du moment (`cible.voir` est strict : un admin hors du clan n'arrive pas ici).
    member: bool,
    mine: HashSet<String>,
}

impl<'a> Viewer<'a> {
    async fn new(ctx: &'a Ctx, session: &Session, guild_id: Id<GuildMarker>) -> ApiResult<Self> {
        let me = session.viewer.id.to_string();
        Ok(Self {
            members: Members::new(ctx, guild_id),
            manager: session.can(guild_id, Perm::CibleGerer),
            member: crate::modules::permissions::in_group(ctx, guild_id, session.viewer.id).await?,
            mine: service::my_votes(&ctx.db, &guild_id.to_string(), &me).await?.into_iter().collect(),
            me,
        })
    }

    fn view(&self, entry: &Listed) -> CibleView {
        let cible = &entry.cible;
        CibleView {
            id: cible.id.clone(),
            name: cible.name.clone(),
            district: cible.named_district().as_ref().map(DistrictView::from),
            colony: cible.colony,
            clan: cible.clan.clone(),
            notes: cible.notes.clone(),
            label: cible.place(),
            status: cible.status().into(),
            server_id: entry.server_id.clone(),
            captures: (1..=entry.captures).collect(),
            votes: entry.votes,
            mine: self.mine.contains(&cible.id),
            op_id: cible.op_id.clone(),
            thread_url: publish::link(cible),
            created_by: self.members.get(&cible.created_by),
            created_at: iso_db(cible.created_at),
            updated_by: self.members.get(&cible.updated_by),
            updated_at: iso_db(cible.updated_at),
            closed_at: cible.closed_at.map(iso_db),
            can_edit: self.member && may_edit(&self.me, &cible.created_by, self.manager, !cible.is_open()).is_ok(),
        }
    }
}

/// Galerie des cibles : ouvertes et closes au wipe (`cible.voir`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/cibles", tag = "cibles", operation_id = "getCibles",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Galerie des cibles", body = CiblesBoard),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn show(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require(&guild, Perm::CibleVoir)?;
    let viewer = Viewer::new(&ctx, &session, guild_id).await?;
    let listed = service::list(&ctx.db, &guild_id.to_string(), GALLERY_LIMIT).await?;
    Ok(json(&CiblesBoard {
        cibles: listed.iter().map(|entry| viewer.view(entry)).collect(),
        can_manage: viewer.manager,
        can_create_op: viewer.member && session.can(guild_id, Perm::OpCreer),
    }))
}

/// Capture d'une cible (`cible.voir`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/cibles/{cible}/captures/{position}", tag = "cibles",
    operation_id = "getCibleCapture",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("cible" = String, Path, description = "Identifiant de la cible"),
        ("position" = i64, Path, description = "Position de la capture, 1 à 4"),
    ),
    responses(
        (status = 200, description = "Image", body = Vec<u8>, content_type = "image/*"),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Capture introuvable", body = super::ErrorBody),
    )
)]
pub async fn capture(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, cible, position)): Path<(String, String, String)>,
) -> ApiResult<HttpResponse> {
    const NO_CAPTURE: &str = "Cette capture n'existe pas (ou plus) sur ce serveur.";
    let guild_id = session.require(&guild, Perm::CibleVoir)?;
    // Position lue à la main : une adresse illisible reçoit le même 404 en français qu'une capture absente.
    let position: i64 = position.trim().parse().map_err(|_| ApiError::not_found(NO_CAPTURE))?;
    let capture = service::capture(&ctx.db, &guild_id.to_string(), cible.trim(), position)
        .await?
        .ok_or_else(|| ApiError::not_found(NO_CAPTURE))?;
    Ok((
        [
            (header::CONTENT_TYPE, capture.content_type),
            // Donnée sensible : jamais dans un cache partagé ; une capture ne change pas.
            (header::CACHE_CONTROL, "private, max-age=86400".to_owned()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
        ],
        capture.data,
    )
        .into_response())
}

async fn one(ctx: &Ctx, session: &Session, guild_id: Id<GuildMarker>, id: &str) -> ApiResult<CibleView> {
    let viewer = Viewer::new(ctx, session, guild_id).await?;
    let entry = service::listed(&ctx.db, &guild_id.to_string(), id)
        .await?
        .ok_or_else(|| ApiError::not_found(actions::NO_CIBLE))?;
    Ok(viewer.view(&entry))
}

/// Refus d'un parcours des cibles, avec le bon code HTTP.
fn refused(message: String) -> ApiError {
    match message.as_str() {
        actions::NO_CIBLE => ApiError::not_found(message),
        NOT_EDITOR => ApiError::forbidden(message),
        CLOSED | actions::OP_OPEN | actions::CONVERTING => ApiError::new(StatusCode::CONFLICT, message),
        _ => ApiError::invalid(message),
    }
}

/// Saisie d'une cible (champs facultatifs vides : effacés).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CibleInput {
    /// 60 caractères au plus.
    pub name: String,
    /// District tel qu'affiché en jeu (« Fall Rock », ou « Fall Rock T2 ») ; vide : inchangé.
    #[serde(default)]
    pub district: String,
    /// Niveau, 1 à 3 : obligatoire pour un district nouveau, ignoré s'il est connu (un écart est refusé).
    #[serde(default)]
    pub tier: Option<i64>,
    /// 1 à 51.
    pub colony: i64,
    /// 60 caractères au plus.
    #[serde(default)]
    pub clan: String,
    /// 1000 caractères au plus.
    #[serde(default)]
    pub notes: String,
}

/// Corrige une fiche : son auteur, ou `cible.gerer`.
#[utoipa::path(
    put, path = "/api/guilds/{guild}/cibles/{cible}", tag = "cibles", operation_id = "updateCible",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("cible" = String, Path, description = "Identifiant de la cible"),
    ),
    request_body = CibleInput,
    responses(
        (status = 200, description = "Fiche à jour", body = CibleView),
        (status = 403, description = "Droit insuffisant : ni auteur ni `cible.gerer`", body = super::ErrorBody),
        (status = 404, description = "Cible introuvable", body = super::ErrorBody),
        (status = 409, description = "Cible close au wipe", body = super::ErrorBody),
        (status = 422, description = "Saisie invalide, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn update(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, cible)): Path<(String, String)>,
    JsonBody(body): JsonBody<CibleInput>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::CibleVoir)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let form = Form {
        name: &body.name,
        district: Some(body.district.as_str()).filter(|d| !d.trim().is_empty()),
        tier: body.tier,
        colony: Some(body.colony),
        clan: &body.clan,
        notes: &body.notes,
    };
    let details = parse_form(&form).map_err(ApiError::invalid)?;
    let manager = session.can(guild_id, Perm::CibleGerer);
    let me = session.viewer.id.to_string();
    let saved =
        actions::update(&ctx, &guild_id.to_string(), cible.trim(), &details, &me, manager).await?.map_err(refused)?;
    record(&ctx, &session, guild_id, Entry::new(Action::CibleUpdate, None, views::journal(&saved))).await;
    Ok(json(&one(&ctx, &session, guild_id, &saved.id).await?))
}

/// Statut voulu.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CibleStatusInput {
    pub status: CibleStatus,
}

/// Change le statut d'une cible : son auteur, ou `cible.gerer`.
#[utoipa::path(
    put, path = "/api/guilds/{guild}/cibles/{cible}/statut", tag = "cibles", operation_id = "setCibleStatus",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("cible" = String, Path, description = "Identifiant de la cible"),
    ),
    request_body = CibleStatusInput,
    responses(
        (status = 200, description = "Cible à jour", body = CibleView),
        (status = 403, description = "Droit insuffisant : ni auteur ni `cible.gerer`", body = super::ErrorBody),
        (status = 404, description = "Cible introuvable", body = super::ErrorBody),
        (status = 409, description = "Cible close au wipe", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn set_status(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, cible)): Path<(String, String)>,
    JsonBody(body): JsonBody<CibleStatusInput>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::CibleVoir)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let manager = session.can(guild_id, Perm::CibleGerer);
    let me = session.viewer.id.to_string();
    let changed = actions::set_status(&ctx, &guild_id.to_string(), cible.trim(), body.status.into(), &me, manager)
        .await?
        .map_err(refused)?;
    if let Some(changed) = &changed {
        record(&ctx, &session, guild_id, Entry::new(Action::CibleStatus, None, views::journal_status(changed))).await;
    }
    Ok(json(&one(&ctx, &session, guild_id, cible.trim()).await?))
}

/// Intérêt voulu.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CibleInterest {
    pub interested: bool,
}

/// Ajoute ou retire l'intérêt de la personne connectée (membre du clan).
#[utoipa::path(
    put, path = "/api/guilds/{guild}/cibles/{cible}/interet", tag = "cibles", operation_id = "setCibleInterest",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("cible" = String, Path, description = "Identifiant de la cible"),
    ),
    request_body = CibleInterest,
    responses(
        (status = 200, description = "Cible à jour", body = CibleView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Cible introuvable", body = super::ErrorBody),
        (status = 409, description = "Cible close au wipe", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn set_interest(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, cible)): Path<(String, String)>,
    JsonBody(body): JsonBody<CibleInterest>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::CibleVoir)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let me = session.viewer.id.to_string();
    actions::vote(&ctx, &guild_id.to_string(), cible.trim(), &me, Some(body.interested)).await?.map_err(refused)?;
    Ok(json(&one(&ctx, &session, guild_id, cible.trim()).await?))
}

/// Date et heure de l'op de raid.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CibleOpInput {
    /// `AAAA-MM-JJ` ; absent : aujourd'hui (heure de Paris).
    pub date: Option<String>,
    /// `HH:MM`, heure de Paris.
    pub time: String,
}

/// Convertit une cible en op de raid sur son serveur de jeu (`op.creer`) ; la cible passe « planifiée ».
#[utoipa::path(
    post, path = "/api/guilds/{guild}/cibles/{cible}/op", tag = "cibles", operation_id = "convertCible",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("cible" = String, Path, description = "Identifiant de la cible"),
    ),
    request_body = CibleOpInput,
    responses(
        (status = 201, description = "Op créée, cible planifiée", body = CibleView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Cible introuvable", body = super::ErrorBody),
        (status = 409, description = "Cible close, ou une op ouverte en est déjà née", body = super::ErrorBody),
        (status = 422, description = "Date ou heure invalide, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn convert(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, cible)): Path<(String, String)>,
    JsonBody(body): JsonBody<CibleOpInput>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::CibleVoir)?;
    session.require(&guild, Perm::OpCreer)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let me = session.viewer.id.to_string();
    let date = body.date.as_deref().map(str::trim).filter(|d| !d.is_empty()).map(super::ops::french_day).transpose()?;
    let when = (date.as_deref(), body.time.as_str());
    let converted = actions::convert(&ctx, &guild_id.to_string(), cible.trim(), when, &me).await?.map_err(refused)?;
    let op = &converted.created.op;
    record(&ctx, &session, guild_id, Entry::new(Action::OpCreate, None, ops::views::journal_created(op))).await;
    record(&ctx, &session, guild_id, Entry::new(Action::CibleOp, None, views::journal(&converted.cible))).await;
    Ok(created(&one(&ctx, &session, guild_id, &converted.cible.id).await?))
}

/// Champ CSV : entre guillemets s'il le faut ; une formule (`=`, `+`, `-`, `@`)
/// est neutralisée pour les tableurs.
fn csv_field(value: &str) -> String {
    let value = if value.starts_with(['=', '+', '-', '@']) { format!("'{value}") } else { value.to_owned() };
    if value.contains([';', '"', '\n', '\r']) { format!("\"{}\"", value.replace('"', "\"\"")) } else { value }
}

fn paris(at: DbTime) -> String {
    at.paris().strftime("%d/%m/%Y %H:%M").to_string()
}

/// Toutes les cibles au format CSV (`cible.gerer`) ; l'export est journalisé.
#[utoipa::path(
    get, path = "/api/guilds/{guild}/cibles.csv", tag = "cibles", operation_id = "exportCibles",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Export CSV (séparateur `;`)", body = String, content_type = "text/csv"),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn export(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
) -> ApiResult<HttpResponse> {
    let guild_id = session.require(&guild, Perm::CibleGerer)?;
    let members = Members::new(&ctx, guild_id);
    let listed = service::list(&ctx.db, &guild_id.to_string(), EXPORT_LIMIT).await?;
    let mut csv = String::from(
        "\u{feff}Nom;Serveur;District;Niveau;Colonie;Clan;Statut;Intéressés;Repérée par;Repérée le;Close le;Notes\r\n",
    );
    for entry in &listed {
        let cible = &entry.cible;
        let fields = [
            cible.name.clone(),
            entry.server_id.clone().unwrap_or_default(),
            cible.named_district().map_or_else(|| format!("District {}", cible.district), |d| d.name),
            cible.named_district().map(|d| districts::tier_label(d.tier)).unwrap_or_default(),
            cible.colony.to_string(),
            cible.clan.clone().unwrap_or_default(),
            cible.status().label().to_owned(),
            entry.votes.to_string(),
            members.get(&cible.created_by).name,
            paris(cible.created_at),
            cible.closed_at.map(paris).unwrap_or_default(),
            cible.notes.clone().unwrap_or_default(),
        ];
        csv.push_str(&fields.iter().map(|f| csv_field(f)).collect::<Vec<_>>().join(";"));
        csv.push_str("\r\n");
    }
    let details = format!("{} cible(s)", listed.len());
    record(&ctx, &session, guild_id, Entry::new(Action::CibleExport, None, details)).await;
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"cibles.csv\""),
            (header::CACHE_CONTROL, "no-store"),
        ],
        csv,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::csv_field;

    #[test]
    fn a_csv_field_cannot_carry_a_spreadsheet_formula() {
        assert_eq!(csv_field("Entrepôt"), "Entrepôt");
        for formula in ["=HYPERLINK(\"x\")", "+33", "-1", "@SUM(A1)"] {
            assert!(csv_field(formula).trim_start_matches('"').starts_with('\''), "{formula}");
        }
        assert_eq!(csv_field("=1+1"), "'=1+1");
        assert_eq!(csv_field("[KRA]; tourelles"), "\"[KRA]; tourelles\"");
        assert_eq!(csv_field("dit \"le fort\""), "\"dit \"\"le fort\"\"\"");
        assert_eq!(csv_field("ligne 1\nligne 2"), "\"ligne 1\nligne 2\"");
        assert_eq!(csv_field("=A1;B1"), "\"'=A1;B1\"");
    }
}
