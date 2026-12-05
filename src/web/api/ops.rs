//! Ops du clan : tableau (ops à venir avec réponses et composition, ops
//! passées), création, réponse, clôture, export iCalendar.
//!
//! Mêmes parcours que les commandes `/op` (`modules::ops::actions`) : le
//! message de l'op, le panneau Discord et le direct sont rafraîchis pareil, et
//! création, clôture et annulation sont journalisées.

use super::{
    ApiError, ApiResult, JsonBody, MemberRef, Members, Session, clan::record, created, iso_db, json, require_member,
};
use crate::{
    context::{Context, Ctx},
    discord::site,
    modules::{
        audit::{Action, Entry},
        cycle::{panel::server_label, service as cycles},
        ops::{
            self, Kind, Outcome, PhaseKind, Status,
            actions::{self, OpForm},
            calendar,
            compose::Composition,
            config, current_phase, next_combat, phases, publish,
            service::{self as service, Op, Response},
            views,
        },
        permissions::Perm,
    },
    util::time::DbTime,
};
use axum::{
    extract::{Path, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response as HttpResponse},
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use twilight_model::id::{Id, marker::GuildMarker};
use utoipa::ToSchema;

/// Ops closes montrées sous les ops à venir.
const PAST_LIMIT: i64 = 10;
/// L'export calendrier reprend les ops closes de ce nombre de jours.
const CALENDAR_PAST_DAYS: i64 = 30;

// ---------------------------------------------------------------------------
// Valeurs fixes

/// Type d'op.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum OpKind {
    Commerce,
    District,
    Braquage,
    Raid,
    Defense,
}

impl From<Kind> for OpKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Commerce => Self::Commerce,
            Kind::District => Self::District,
            Kind::Braquage => Self::Braquage,
            Kind::Raid => Self::Raid,
            Kind::Defense => Self::Defense,
        }
    }
}

impl From<OpKind> for Kind {
    fn from(kind: OpKind) -> Self {
        match kind {
            OpKind::Commerce => Self::Commerce,
            OpKind::District => Self::District,
            OpKind::Braquage => Self::Braquage,
            OpKind::Raid => Self::Raid,
            OpKind::Defense => Self::Defense,
        }
    }
}

/// Réponse à une op.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum OpStatus {
    Present,
    Retard,
    Absent,
}

impl From<Status> for OpStatus {
    fn from(status: Status) -> Self {
        match status {
            Status::Present => Self::Present,
            Status::Retard => Self::Retard,
            Status::Absent => Self::Absent,
        }
    }
}

impl From<OpStatus> for Status {
    fn from(status: OpStatus) -> Self {
        match status {
            OpStatus::Present => Self::Present,
            OpStatus::Retard => Self::Retard,
            OpStatus::Absent => Self::Absent,
        }
    }
}

/// Résultat d'une op close.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum OpOutcome {
    Reussie,
    Echouee,
    Annulee,
}

impl From<Outcome> for OpOutcome {
    fn from(outcome: Outcome) -> Self {
        match outcome {
            Outcome::Reussie => Self::Reussie,
            Outcome::Echouee => Self::Echouee,
            Outcome::Annulee => Self::Annulee,
        }
    }
}

impl From<OpOutcome> for Outcome {
    fn from(outcome: OpOutcome) -> Self {
        match outcome {
            OpOutcome::Reussie => Self::Reussie,
            OpOutcome::Echouee => Self::Echouee,
            OpOutcome::Annulee => Self::Annulee,
        }
    }
}

/// Phase d'un conflit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum OpPhase {
    /// Enchères (commerce) ou revendications (district).
    Encheres,
    Pause,
    Combat,
}

impl From<PhaseKind> for OpPhase {
    fn from(kind: PhaseKind) -> Self {
        match kind {
            PhaseKind::Encheres => Self::Encheres,
            PhaseKind::Pause => Self::Pause,
            PhaseKind::Combat => Self::Combat,
        }
    }
}

// ---------------------------------------------------------------------------
// Vues

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PhaseView {
    pub phase: OpPhase,
    pub starts_at: String,
    pub ends_at: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResponseView {
    pub member: MemberRef,
    pub status: OpStatus,
    /// Posée d'office par une absence déclarée.
    pub from_absence: bool,
    pub responded_at: String,
}

#[derive(Debug, Default, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OpCounts {
    pub present: usize,
    pub retard: usize,
    pub absent: usize,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TitulaireView {
    pub member: MemberRef,
    /// Pas encore répondu : `null`.
    #[schema(required = true)]
    pub status: Option<OpStatus>,
}

/// Une équipe du cycle dans la composition de l'op.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeamLineView {
    pub team_id: String,
    pub name: String,
    pub titulaires: Vec<TitulaireView>,
    /// Remplaçants de l'équipe qui viennent et prennent une place du trio.
    pub fill: Vec<MemberRef>,
    /// Places encore libres dans le trio.
    pub missing: usize,
    /// Proposés pour ces places : réserve, puis membres sans équipe qui viennent.
    pub suggested: Vec<MemberRef>,
    /// Personne de l'équipe ne vient.
    pub absent: bool,
}

/// Composition par trios entiers (op liée à un cycle en cours).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CompositionView {
    pub teams: Vec<TeamLineView>,
    /// Trios nécessaires pour l'effectif (`null` : effectif libre).
    #[schema(required = true)]
    pub needed_trios: Option<usize>,
    pub complete_trios: usize,
    /// Viennent sans place dans un trio ni proposition.
    pub free: Vec<MemberRef>,
}

fn composition_view(composition: &Composition, members: &Members<'_>) -> CompositionView {
    let refs = |ids: &[String]| ids.iter().map(|id| members.get(id)).collect::<Vec<_>>();
    CompositionView {
        teams: composition
            .teams
            .iter()
            .map(|line| TeamLineView {
                team_id: line.team_id.clone(),
                name: line.name.clone(),
                titulaires: line
                    .titulaires
                    .iter()
                    .map(|(id, status)| TitulaireView { member: members.get(id), status: status.map(OpStatus::from) })
                    .collect(),
                fill: refs(&line.fill),
                missing: line.missing,
                suggested: refs(&line.suggested),
                absent: line.absent(),
            })
            .collect(),
        needed_trios: composition.needed_trios,
        complete_trios: composition.complete_trios(),
        free: refs(&composition.free),
    }
}

/// Une op.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OpView {
    pub id: String,
    pub kind: OpKind,
    /// Titre saisi (le libellé du type s'il n'y en a pas).
    pub title: String,
    /// Titre complet, comme sur Discord (« 🏪 Conflit de commerce · Port »).
    pub label: String,
    /// Effectif ; `null` : libre.
    #[schema(required = true)]
    pub size: Option<u8>,
    /// Début de l'op ; pour un conflit, début du combat.
    pub starts_at: String,
    /// Fin prévue : fin du combat, ou 1 h après le début.
    pub ends_at: String,
    /// Phases d'un conflit (vide sinon).
    pub phases: Vec<PhaseView>,
    #[schema(required = true)]
    pub current_phase: Option<OpPhase>,
    /// Serveur de jeu du cycle de l'op, s'il est encore en cours.
    #[schema(required = true)]
    pub server: Option<String>,
    pub created_by: MemberRef,
    /// Message de l'op sur Discord.
    #[schema(required = true)]
    pub message_url: Option<String>,
    /// Vocal d'op ouvert.
    #[schema(required = true)]
    pub voice_channel_id: Option<String>,
    #[schema(required = true)]
    pub closed_at: Option<String>,
    #[schema(required = true)]
    pub outcome: Option<OpOutcome>,
    #[schema(required = true)]
    pub result_note: Option<String>,
    /// Dans l'ordre des réponses.
    pub responses: Vec<ResponseView>,
    pub counts: OpCounts,
    /// Réponse de la personne connectée.
    #[schema(required = true)]
    pub mine: Option<OpStatus>,
    #[schema(required = true)]
    pub composition: Option<CompositionView>,
}

/// Ce qu'il faut pour dessiner les ops d'un serveur : membres, lien des messages.
struct Viewer<'a> {
    ctx: &'a Ctx,
    members: Members<'a>,
    me: String,
    channel: Option<String>,
    now: DbTime,
}

impl<'a> Viewer<'a> {
    async fn new(ctx: &'a Ctx, session: &Session, guild_id: Id<GuildMarker>) -> ApiResult<Self> {
        let channel = config::get(&ctx.db, &guild_id.to_string()).await?.channel_id;
        Ok(Self {
            ctx,
            members: Members::new(ctx, guild_id),
            me: session.viewer.id.to_string(),
            channel,
            now: DbTime::now(),
        })
    }

    fn link(&self, op: &Op) -> Option<String> {
        match (&self.channel, &op.message_id) {
            (Some(channel), Some(message)) => Some(views::message_link(&op.guild_id, channel, message)),
            _ => None,
        }
    }

    /// Vue d'une op ; la composition seulement si `with_composition` (ops à venir).
    async fn op(&self, op: &Op, with_composition: bool) -> ApiResult<OpView> {
        let (responses, composition, server): (Vec<Response>, Option<Composition>, Option<String>) = if with_composition
        {
            let loaded = publish::load(self.ctx, op).await?;
            (loaded.responses, loaded.composition, loaded.cycle_label)
        } else {
            (service::responses(&self.ctx.db, &op.guild_id, &op.id).await?, None, None)
        };
        let all = phases(op.kind(), op.starts_at);
        let count = |status| responses.iter().filter(|r| r.status == status).count();
        Ok(OpView {
            id: op.id.clone(),
            kind: op.kind().into(),
            title: op.title.clone(),
            label: views::op_title(op),
            size: op.size,
            starts_at: iso_db(op.starts_at),
            ends_at: iso_db(calendar::ends_at(op)),
            current_phase: if op.is_open() { current_phase(&all, self.now).map(|p| p.kind.into()) } else { None },
            phases: all
                .iter()
                .map(|p| PhaseView { phase: p.kind.into(), starts_at: iso_db(p.starts), ends_at: iso_db(p.ends) })
                .collect(),
            server,
            created_by: self.members.get(&op.created_by),
            message_url: self.link(op),
            voice_channel_id: op.voice_channel_id.clone(),
            closed_at: op.closed_at.map(iso_db),
            outcome: op.outcome().map(OpOutcome::from),
            result_note: op.result_note.clone(),
            counts: OpCounts {
                present: count(Status::Present),
                retard: count(Status::Retard),
                absent: count(Status::Absent),
            },
            mine: responses.iter().find(|r| r.user_id == self.me).map(|r| r.status.into()),
            responses: responses
                .iter()
                .map(|r| ResponseView {
                    member: self.members.get(&r.user_id),
                    status: r.status.into(),
                    from_absence: r.from_absence,
                    responded_at: iso_db(r.responded_at),
                })
                .collect(),
            composition: composition.as_ref().map(|c| composition_view(c, &self.members)),
        })
    }
}

/// Un type d'op, pour le formulaire de création.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OpKindInfo {
    pub kind: OpKind,
    pub label: String,
    pub emoji: String,
    /// Conflit : l'heure saisie est celle du combat, les phases en découlent.
    pub conflict: bool,
    #[schema(required = true)]
    pub default_size: Option<u8>,
    /// Effectifs permis (`null` : de 1 à `maxSize`).
    #[schema(required = true)]
    pub sizes: Option<Vec<u8>>,
    /// Prochain combat (conflits seulement), proposé dans le formulaire.
    #[schema(required = true)]
    pub next_combat: Option<String>,
}

/// Serveur de jeu en cours, à choisir quand il y en a plusieurs.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OpCycleChoice {
    pub id: String,
    pub label: String,
}

/// Tableau des ops.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OpsBoard {
    /// Ops ouvertes, la plus proche d'abord.
    pub upcoming: Vec<OpView>,
    /// Dernières ops closes, la plus récente d'abord.
    pub past: Vec<OpView>,
    /// `op.creer` : créer, clore, annuler.
    pub can_create: bool,
    /// `op.assiduite` : assiduité et absences de tous.
    pub can_see_attendance: bool,
    pub kinds: Vec<OpKindInfo>,
    pub max_size: u8,
    /// Serveurs de jeu en cours (choix obligatoire s'il y en a plusieurs).
    pub cycles: Vec<OpCycleChoice>,
}

async fn board(ctx: &Ctx, session: &Session, guild_id: Id<GuildMarker>) -> ApiResult<OpsBoard> {
    let gid = guild_id.to_string();
    let viewer = Viewer::new(ctx, session, guild_id).await?;
    let mut upcoming = Vec::new();
    for op in service::open(&ctx.db, &gid).await? {
        upcoming.push(viewer.op(&op, true).await?);
    }
    let mut past = Vec::new();
    for op in service::closed(&ctx.db, &gid, PAST_LIMIT).await? {
        past.push(viewer.op(&op, false).await?);
    }
    let kinds = Kind::ALL
        .iter()
        .map(|&kind| OpKindInfo {
            kind: kind.into(),
            label: kind.label().to_owned(),
            emoji: kind.emoji().to_owned(),
            conflict: kind.is_conflict(),
            default_size: kind.default_size(),
            sizes: kind.sizes().map(<[u8]>::to_vec),
            next_combat: kind.is_conflict().then(|| iso_db(next_combat(kind, viewer.now))),
        })
        .collect();
    let cycles = cycles::active(&ctx.db, &gid)
        .await?
        .into_iter()
        .map(|c| OpCycleChoice { label: server_label(&c.server_id, c.server_name.as_deref()), id: c.id })
        .collect();
    Ok(OpsBoard {
        upcoming,
        past,
        can_create: session.can(guild_id, Perm::OpCreer),
        can_see_attendance: session.can(guild_id, Perm::OpAssiduite),
        kinds,
        max_size: ops::MAX_SIZE,
        cycles,
    })
}

/// Ops à venir avec réponses et composition, et dernières ops closes (`op.repondre`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/ops", tag = "ops", operation_id = "getOps",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Tableau des ops", body = OpsBoard),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn show(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require(&guild, Perm::OpRepondre)?;
    Ok(json(&board(&ctx, &session, guild_id).await?))
}

// ---------------------------------------------------------------------------
// Écritures

async fn find_op(ctx: &Ctx, guild_id: Id<GuildMarker>, id: &str) -> ApiResult<Op> {
    service::get(&ctx.db, &guild_id.to_string(), id.trim()).await?.ok_or_else(|| ApiError::not_found(actions::NO_OP))
}

async fn one(ctx: &Ctx, session: &Session, guild_id: Id<GuildMarker>, op: &Op) -> ApiResult<OpView> {
    Viewer::new(ctx, session, guild_id).await?.op(op, op.is_open()).await
}

/// Op à créer.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OpCreate {
    pub kind: OpKind,
    /// 60 caractères au plus ; absent : le libellé du type.
    pub title: Option<String>,
    /// Jour `YYYY-MM-DD` (heure de Paris) ; absent : aujourd'hui.
    pub date: Option<String>,
    /// `HH:MM`, heure de Paris ; pour un conflit, heure du combat.
    pub time: String,
    /// Effectif : 3, 6 ou 12 pour le commerce, 12 pour le district, libre sinon.
    pub size: Option<i64>,
    /// Cycle de l'op, obligatoire quand plusieurs serveurs de jeu sont en cours.
    pub cycle_id: Option<String>,
}

/// Jour `YYYY-MM-DD` du site, en `JJ/MM/AAAA` des parcours communs.
pub(super) fn french_day(raw: &str) -> ApiResult<String> {
    NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d")
        .map(|day| day.format("%d/%m/%Y").to_string())
        .map_err(|_| ApiError::invalid("Date illisible : AAAA-MM-JJ attendu."))
}

/// Crée une op et la publie dans le salon des ops (`op.creer`).
#[utoipa::path(
    post, path = "/api/guilds/{guild}/ops", tag = "ops", operation_id = "createOp",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = OpCreate,
    responses(
        (status = 201, description = "Op créée", body = OpView),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 422, description = "Date, heure, effectif ou serveur de jeu invalide", body = super::ErrorBody),
    )
)]
pub async fn create(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(body): JsonBody<OpCreate>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::OpCreer)?;
    let form = OpForm {
        kind: Some(body.kind.into()),
        title: body.title,
        date: body.date.as_deref().map(str::trim).filter(|d| !d.is_empty()).map(french_day).transpose()?,
        time: body.time,
        size: body.size,
        cycle: body.cycle_id,
    };
    let me = session.viewer.id.to_string();
    let made = actions::create(&ctx, &guild_id.to_string(), &form, &me).await?.map_err(ApiError::invalid)?;
    let entry = Entry::new(Action::OpCreate, None, views::journal_created(&made.op));
    record(&ctx, &session, guild_id, entry).await;
    Ok(created(&one(&ctx, &session, guild_id, &made.op).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OpAnswer {
    pub status: OpStatus,
}

/// Répond à une op : présent, en retard ou absent (`op.repondre`, membre du clan).
#[utoipa::path(
    put, path = "/api/guilds/{guild}/ops/{op}/reponse", tag = "ops", operation_id = "answerOp",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("op" = String, Path, description = "Identifiant de l'op"),
    ),
    request_body = OpAnswer,
    responses(
        (status = 200, description = "Op à jour", body = OpView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Op introuvable", body = super::ErrorBody),
        (status = 409, description = "Op close", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn answer(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, op)): Path<(String, String)>,
    JsonBody(body): JsonBody<OpAnswer>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::OpRepondre)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let op = find_op(&ctx, guild_id, &op).await?;
    let me = session.viewer.id.to_string();
    let op = actions::respond(&ctx, &guild_id.to_string(), &op.id, &me, body.status.into())
        .await?
        .map_err(|message| ApiError::new(StatusCode::CONFLICT, message))?;
    Ok(json(&one(&ctx, &session, guild_id, &op).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OpClose {
    /// `annulee` : l'op n'a pas eu lieu (elle ne compte pas dans l'assiduité).
    pub outcome: OpOutcome,
    /// 200 caractères au plus : butin, adversaire…
    pub note: Option<String>,
}

/// Clôt une op avec son résultat, ou l'annule (`op.creer`, journal).
#[utoipa::path(
    post, path = "/api/guilds/{guild}/ops/{op}/cloture", tag = "ops", operation_id = "closeOp",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("op" = String, Path, description = "Identifiant de l'op"),
    ),
    request_body = OpClose,
    responses(
        (status = 200, description = "Op close", body = OpView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Op introuvable", body = super::ErrorBody),
        (status = 409, description = "Déjà close", body = super::ErrorBody),
    )
)]
pub async fn close(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, op)): Path<(String, String)>,
    JsonBody(body): JsonBody<OpClose>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::OpCreer)?;
    let op = find_op(&ctx, guild_id, &op).await?;
    let outcome: Outcome = body.outcome.into();
    let me = session.viewer.id.to_string();
    let op = actions::close(&ctx, &guild_id.to_string(), &op.id, outcome, body.note.as_deref(), &me)
        .await?
        .map_err(|message| ApiError::new(StatusCode::CONFLICT, message))?;
    let action = if outcome == Outcome::Annulee { Action::OpCancel } else { Action::OpClose };
    record(&ctx, &session, guild_id, Entry::new(action, None, views::journal_closed(&op, outcome))).await;
    Ok(json(&one(&ctx, &session, guild_id, &op).await?))
}

// ---------------------------------------------------------------------------
// Export calendrier

/// Ops ouvertes et ops closes des 30 derniers jours au format iCalendar, à
/// importer dans un agenda (`op.repondre`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/ops.ics", tag = "ops", operation_id = "getOpsCalendar",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Calendrier", body = String, content_type = "text/calendar"),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn calendar(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
) -> ApiResult<HttpResponse> {
    let guild_id = session.require(&guild, Perm::OpRepondre)?;
    let gid = guild_id.to_string();
    let now = DbTime::now();
    let since = DbTime(now.0 - chrono::Duration::days(CALENDAR_PAST_DAYS));
    let mut ops = service::open(&ctx.db, &gid).await?;
    ops.extend(service::closed(&ctx.db, &gid, 200).await?.into_iter().filter(|op| op.starts_at >= since));
    let channel = config::get(&ctx.db, &gid).await?.channel_id;
    let page = site::url(&ctx, guild_id, site::Page::Ops);
    let entries: Vec<calendar::Entry<'_>> = ops
        .iter()
        .map(|op| calendar::Entry {
            op,
            url: match (&channel, &op.message_id) {
                (Some(channel), Some(message)) => Some(views::message_link(&gid, channel, message)),
                _ => page.clone(),
            },
        })
        .collect();
    let name = ctx.cache.guild(guild_id).map_or_else(|| "Ops".to_owned(), |g| format!("Ops · {}", g.name()));
    let body = calendar::ics(&name, &entries, now);
    Ok((
        [
            (header::CONTENT_TYPE, "text/calendar; charset=utf-8"),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"ops.ics\""),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response())
}
