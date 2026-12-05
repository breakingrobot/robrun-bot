//! Recherche de mates : tableau (recherches en cours, historique, abonnements,
//! joueurs en jeu sans équipe connectée), lancer, rejoindre, quitter, clore,
//! abonnements.
//!
//! Mêmes parcours que `/mates` (`modules::mates::actions`) : message de la
//! recherche, panneau Discord, appels, vocal de groupe et direct suivent
//! pareil ; lancement et clôture sont journalisés.

use super::{
    ApiError, ApiResult, JsonBody, MemberRef, Members, Session, clan::record, created, iso_db, json, require_member,
};
use crate::{
    context::{Context, Ctx},
    modules::{
        audit::{Action, Entry},
        mates::{
            ACTIVITIES, GROUP_MAX, GROUP_MIN, actions, config, expires_at, may_close, publish,
            service::{self, Search},
            views,
        },
        permissions::Perm,
    },
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use twilight_model::id::{Id, marker::GuildMarker};
use utoipa::ToSchema;

/// Recherches closes montrées sous les recherches en cours.
const HISTORY_LIMIT: i64 = 20;

/// Activité prédéfinie.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MatesActivity {
    pub code: String,
    pub label: String,
    pub emoji: String,
    /// Taille habituelle du groupe, lanceur compris.
    pub size: i64,
}

/// État d'une recherche.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MatesStatus {
    /// Des places restent à prendre.
    Ouverte,
    /// Groupe complet, encore sur le tableau.
    Complete,
    /// Close à la main, expirée ou retirée du tableau.
    Close,
}

/// Une recherche.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MatesSearchView {
    pub id: String,
    /// Code de l'activité.
    pub activity: String,
    /// « 💰 Braquage ».
    pub title: String,
    pub size: i64,
    #[schema(required = true)]
    pub note: Option<String>,
    pub host: MemberRef,
    /// Lanceur d'abord, puis dans l'ordre d'arrivée.
    pub members: Vec<MemberRef>,
    pub status: MatesStatus,
    pub created_at: String,
    /// Fin de la recherche si le groupe n'est pas complet d'ici là.
    pub expires_at: String,
    #[schema(required = true)]
    pub filled_at: Option<String>,
    /// Vocal du groupe formé.
    #[schema(required = true)]
    pub voice_channel_id: Option<String>,
    /// Message de la recherche sur Discord.
    #[schema(required = true)]
    pub message_url: Option<String>,
    #[schema(required = true)]
    pub closed_at: Option<String>,
    /// Absent avec `closedAt` : close d'office.
    #[schema(required = true)]
    pub closed_by: Option<MemberRef>,
    /// La personne connectée est dans le groupe.
    pub mine: bool,
    /// La personne connectée peut prendre une place : du clan, places libres, pas dans une autre recherche.
    pub can_join: bool,
    /// La personne connectée peut rendre sa place (pas le lanceur, recherche encore ouverte).
    pub can_leave: bool,
    /// La personne connectée peut clore : du clan, et lanceur ou `mates.gerer`.
    pub can_close: bool,
}

/// Tableau de la recherche de mates.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MatesBoard {
    pub activities: Vec<MatesActivity>,
    pub group_min: i64,
    pub group_max: i64,
    /// Recherches en cours ou groupes formés, la plus récente d'abord.
    pub active: Vec<MatesSearchView>,
    /// Dernières recherches closes.
    pub history: Vec<MatesSearchView>,
    /// Recherche en cours de la personne connectée (une seule à la fois).
    #[schema(required = true)]
    pub my_search_id: Option<String>,
    /// Codes des activités suivies par la personne connectée.
    pub subscriptions: Vec<String>,
    /// Joueurs en jeu sans équipe connectée (hors comptes masqués et recherches en cours).
    pub suggestions: Vec<MemberRef>,
    /// `mates.gerer` : clore toute recherche.
    pub can_manage: bool,
}

/// Ce qu'il faut pour dessiner la recherche de mates d'un serveur.
struct Viewer<'a> {
    ctx: &'a Ctx,
    members: Members<'a>,
    me: String,
    manager: bool,
    /// Du clan : seul un membre agit en son nom (un admin hors du clan regarde).
    member: bool,
    channel: Option<String>,
    /// Recherche en cours de la personne.
    current: Option<String>,
}

impl<'a> Viewer<'a> {
    async fn new(ctx: &'a Ctx, session: &Session, guild_id: Id<GuildMarker>) -> ApiResult<Self> {
        let gid = guild_id.to_string();
        let me = session.viewer.id.to_string();
        Ok(Self {
            ctx,
            members: Members::new(ctx, guild_id),
            current: service::open_search_of(&ctx.db, &gid, &me).await?,
            me,
            manager: session.can(guild_id, Perm::MatesGerer),
            member: crate::modules::permissions::in_group(ctx, guild_id, session.viewer.id).await?,
            channel: config::get(&ctx.db, &gid).await?.channel_id,
        })
    }

    async fn search(&self, search: &Search) -> ApiResult<MatesSearchView> {
        let members = service::members(&self.ctx.db, &search.guild_id, &search.id).await?;
        let slot = search.slot(&members);
        let mine = slot.has(&self.me);
        let status = match (search.is_open(), search.filled_at) {
            (false, _) => MatesStatus::Close,
            (true, Some(_)) => MatesStatus::Complete,
            (true, None) => MatesStatus::Ouverte,
        };
        let free = self.current.as_deref().is_none_or(|current| current == search.id);
        Ok(MatesSearchView {
            id: search.id.clone(),
            activity: search.activity.clone(),
            title: views::search_title(search),
            size: search.size,
            note: search.note.clone(),
            host: self.members.get(&search.host_id),
            members: members.iter().map(|user| self.members.get(user)).collect(),
            status,
            created_at: iso_db(search.created_at),
            expires_at: iso_db(expires_at(search.created_at)),
            filled_at: search.filled_at.map(iso_db),
            voice_channel_id: search.voice_channel_id.clone(),
            message_url: publish::link(self.channel.as_deref(), search),
            closed_at: search.closed_at.map(iso_db),
            closed_by: search.closed_by.as_deref().map(|user| self.members.get(user)),
            mine,
            can_join: self.member && search.is_searching() && !mine && !slot.is_full() && free,
            can_leave: self.member && search.is_searching() && mine && search.host_id != self.me,
            can_close: self.member && search.is_open() && may_close(&self.me, &search.host_id, self.manager),
        })
    }
}

async fn board(ctx: &Ctx, session: &Session, guild_id: Id<GuildMarker>) -> ApiResult<MatesBoard> {
    let gid = guild_id.to_string();
    let viewer = Viewer::new(ctx, session, guild_id).await?;
    let mut active = Vec::new();
    for search in service::active(&ctx.db, &gid).await? {
        active.push(viewer.search(&search).await?);
    }
    let mut history = Vec::new();
    for search in service::history(&ctx.db, &gid, HISTORY_LIMIT).await? {
        history.push(viewer.search(&search).await?);
    }
    let suggestions = actions::suggestions(ctx, &gid, &viewer.me).await?;
    Ok(MatesBoard {
        activities: ACTIVITIES
            .iter()
            .map(|a| MatesActivity {
                code: a.code.to_owned(),
                label: a.label.to_owned(),
                emoji: a.emoji.to_owned(),
                size: a.size,
            })
            .collect(),
        group_min: GROUP_MIN,
        group_max: GROUP_MAX,
        active,
        history,
        my_search_id: viewer.current.clone(),
        subscriptions: service::subscriptions(&ctx.db, &gid, &viewer.me).await?,
        suggestions: suggestions.iter().map(|user| viewer.members.get(user)).collect(),
        can_manage: viewer.manager,
    })
}

/// Recherches en cours, historique, abonnements et joueurs seuls en jeu (`mates.chercher`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/mates", tag = "mates", operation_id = "getMates",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Tableau de la recherche de mates", body = MatesBoard),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn show(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require(&guild, Perm::MatesChercher)?;
    Ok(json(&board(&ctx, &session, guild_id).await?))
}

async fn one(ctx: &Ctx, session: &Session, guild_id: Id<GuildMarker>, search: &Search) -> ApiResult<MatesSearchView> {
    Viewer::new(ctx, session, guild_id).await?.search(search).await
}

/// Recherche à lancer.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MatesSearchCreate {
    /// Code d'une activité prédéfinie.
    pub activity: String,
    /// Joueurs voulus, lanceur compris (2 ou 3) ; absent : la taille habituelle de l'activité.
    pub size: Option<i64>,
    /// Précision, 100 caractères au plus.
    pub note: Option<String>,
}

/// Lance une recherche : publiée sur Discord, abonnés de l'activité appelés.
#[utoipa::path(
    post, path = "/api/guilds/{guild}/mates/recherches", tag = "mates", operation_id = "launchMatesSearch",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = MatesSearchCreate,
    responses(
        (status = 201, description = "Recherche lancée", body = MatesSearchView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 409, description = "Déjà dans une recherche en cours, ou trois recherches lancées dans l'heure", body = super::ErrorBody),
        (status = 422, description = "Activité, taille ou précision invalide, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn launch(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(body): JsonBody<MatesSearchCreate>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::MatesChercher)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let me = session.viewer.id.to_string();
    let input = (body.activity.as_str(), body.size, body.note.as_deref());
    let search = actions::launch(&ctx, &guild_id.to_string(), input, &me).await?.map_err(|message| {
        if message == actions::BUSY || actions::is_limited(&message) {
            ApiError::new(StatusCode::CONFLICT, super::raid::plain_times(&message))
        } else {
            ApiError::invalid(message)
        }
    })?;
    record(&ctx, &session, guild_id, Entry::new(Action::MatesSearch, None, views::journal_launched(&search))).await;
    Ok(created(&one(&ctx, &session, guild_id, &search).await?))
}

async fn find(ctx: &Ctx, guild_id: Id<GuildMarker>, id: &str) -> ApiResult<Search> {
    service::get(&ctx.db, &guild_id.to_string(), id.trim())
        .await?
        .ok_or_else(|| ApiError::not_found(actions::NO_SEARCH))
}

/// Prend une place ; la dernière forme le groupe (vocal temporaire, appel du groupe).
#[utoipa::path(
    put, path = "/api/guilds/{guild}/mates/recherches/{search}/place", tag = "mates", operation_id = "joinMatesSearch",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("search" = String, Path, description = "Identifiant de la recherche"),
    ),
    responses(
        (status = 200, description = "Recherche à jour", body = MatesSearchView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Recherche introuvable", body = super::ErrorBody),
        (status = 409, description = "Close, complète, déjà dedans ou dans une autre recherche", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn join(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, search)): Path<(String, String)>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::MatesChercher)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let search = find(&ctx, guild_id, &search).await?;
    let me = session.viewer.id.to_string();
    let search = actions::join(&ctx, &guild_id.to_string(), &search.id, &me)
        .await?
        .map_err(|message| ApiError::new(StatusCode::CONFLICT, message))?;
    Ok(json(&one(&ctx, &session, guild_id, &search).await?))
}

/// Rend sa place dans une recherche encore ouverte (le lanceur la clôt).
#[utoipa::path(
    delete, path = "/api/guilds/{guild}/mates/recherches/{search}/place", tag = "mates", operation_id = "leaveMatesSearch",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("search" = String, Path, description = "Identifiant de la recherche"),
    ),
    responses(
        (status = 200, description = "Recherche à jour", body = MatesSearchView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Recherche introuvable", body = super::ErrorBody),
        (status = 409, description = "Pas dans le groupe, groupe formé, ou lanceur", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn leave(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, search)): Path<(String, String)>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::MatesChercher)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let search = find(&ctx, guild_id, &search).await?;
    let me = session.viewer.id.to_string();
    let search = actions::leave(&ctx, &guild_id.to_string(), &search.id, &me)
        .await?
        .map_err(|message| ApiError::new(StatusCode::CONFLICT, message))?;
    Ok(json(&one(&ctx, &session, guild_id, &search).await?))
}

/// Clôt une recherche : son lanceur, ou `mates.gerer`.
#[utoipa::path(
    post, path = "/api/guilds/{guild}/mates/recherches/{search}/cloture", tag = "mates", operation_id = "closeMatesSearch",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("search" = String, Path, description = "Identifiant de la recherche"),
    ),
    responses(
        (status = 200, description = "Recherche close", body = MatesSearchView),
        (status = 403, description = "Droit insuffisant : ni lanceur, ni `mates.gerer`", body = super::ErrorBody),
        (status = 404, description = "Recherche introuvable", body = super::ErrorBody),
        (status = 409, description = "Déjà close", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn close(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, search)): Path<(String, String)>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::MatesChercher)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let search = find(&ctx, guild_id, &search).await?;
    let manager = session.can(guild_id, Perm::MatesGerer);
    let me = session.viewer.id.to_string();
    let search =
        actions::close(&ctx, &guild_id.to_string(), &search.id, &me, manager).await?.map_err(
            |message| match message.as_str() {
                actions::NOT_CLOSER => ApiError::new(StatusCode::FORBIDDEN, message),
                actions::NO_SEARCH => ApiError::not_found(message),
                _ => ApiError::new(StatusCode::CONFLICT, message),
            },
        )?;
    record(&ctx, &session, guild_id, Entry::new(Action::MatesClose, None, views::journal_closed(&search))).await;
    Ok(json(&one(&ctx, &session, guild_id, &search).await?))
}

/// Activités suivies.
#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MatesSubscriptions {
    /// Codes d'activités.
    pub activities: Vec<String>,
}

/// Remplace les abonnements de la personne connectée : appelée à chaque nouvelle recherche de ces activités.
#[utoipa::path(
    put, path = "/api/guilds/{guild}/mates/abonnements", tag = "mates", operation_id = "setMatesSubscriptions",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = MatesSubscriptions,
    responses(
        (status = 200, description = "Abonnements à jour", body = MatesSubscriptions),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 422, description = "Activité inconnue, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn set_subscriptions(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(body): JsonBody<MatesSubscriptions>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::MatesChercher)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let me = session.viewer.id.to_string();
    let activities = actions::set_subscriptions(&ctx, &guild_id.to_string(), &me, &body.activities)
        .await?
        .map_err(ApiError::invalid)?;
    Ok(json(&MatesSubscriptions { activities }))
}
