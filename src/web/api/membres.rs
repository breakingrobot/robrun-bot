//! Membres du clan : liste avec liaison Steam, état en jeu et temps de jeu,
//! fiche d'un membre, masquage et liaison du compte Steam, créneau horaire.
//!
//! La connexion Steam (compte prouvé) est ailleurs (`/auth/steam`) : ici, le
//! staff ne fait que lier en secours (`steam.lier_autrui`), comme `/steam lier`.

use super::{
    ApiError, ApiResult, JsonBody, MemberRef, Members, Session,
    clan::{Sight, record, require_clan, require_rank},
    donnees, iso_db, json, no_content, parse_user, require_member,
};
use crate::{
    context::{Context, Ctx},
    modules::{
        audit::{Action, Entry},
        equipes::service::{self as equipes, Role},
        panneaux::{self, Panneau},
        permissions::{Perm, service as permissions},
        steam::{self, ProfileRef, State as SteamState, service as links},
    },
    util::time::{DbTime, days},
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use jiff::ToSpan as _;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use twilight_model::id::{
    Id,
    marker::{GuildMarker, UserMarker},
};
use utoipa::ToSchema;

/// Jours couverts par le temps de jeu d'une fiche.
pub const SHEET_DAYS: u32 = 30;
/// Jours couverts par le temps de jeu de la liste des membres.
pub const WEEK_DAYS: i64 = 7;

// ---------------------------------------------------------------------------
// Formes partagées

/// Ce que Steam montre d'un membre lié.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum PresenceState {
    /// Joue à ROB RUN.
    Ingame,
    /// Joue à un autre jeu.
    Other,
    /// Connecté à Steam, sans jeu.
    Online,
    Offline,
    /// Profil privé : Steam ne dit rien.
    Private,
}

impl From<&SteamState> for PresenceState {
    fn from(state: &SteamState) -> Self {
        match state {
            SteamState::InGame => Self::Ingame,
            SteamState::Other(_) => Self::Other,
            SteamState::Online => Self::Online,
            SteamState::Offline => Self::Offline,
            SteamState::Private => Self::Private,
        }
    }
}

/// Compte Steam lié à un membre.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SteamAccount {
    /// SteamID64.
    pub steam_id: String,
    /// Nom Steam lu au dernier passage.
    #[schema(required = true)]
    pub persona_name: Option<String>,
    #[schema(required = true)]
    pub avatar_url: Option<String>,
    pub profile_url: String,
    /// Prouvé par la connexion Steam (sinon lié en secours par le staff).
    pub verified: bool,
    /// Masqué aux autres membres (le staff le voit toujours).
    pub hidden: bool,
}

impl From<&links::Link> for SteamAccount {
    fn from(link: &links::Link) -> Self {
        Self {
            steam_id: link.steam_id.clone(),
            persona_name: link.persona_name.clone(),
            avatar_url: link.avatar_url.clone(),
            profile_url: steam::profile_url(&link.steam_id),
            verified: link.verified,
            hidden: link.hidden,
        }
    }
}

/// État Steam d'un membre lié au dernier passage.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SteamPresence {
    pub state: PresenceState,
    /// Autre jeu en cours (état `other`).
    #[schema(required = true)]
    pub game_name: Option<String>,
    /// Début de cet état (ISO 8601 UTC).
    pub since: String,
}

impl From<&links::Presence> for SteamPresence {
    fn from(presence: &links::Presence) -> Self {
        Self {
            state: (&presence.state).into(),
            game_name: presence.state.game_name().map(str::to_owned),
            since: iso_db(presence.since),
        }
    }
}

/// Membres liés du serveur, par identifiant Discord.
pub async fn roster(ctx: &Ctx, guild: &str) -> anyhow::Result<HashMap<String, links::Presence>> {
    Ok(links::roster(&ctx.db, guild).await?.into_iter().map(|p| (p.link.user_id.clone(), p)).collect())
}

/// Le membre est-il en jeu, pour qui regarde ? `None` : pas lié, ou masqué.
pub fn in_game(roster: &HashMap<String, links::Presence>, sight: &Sight, user: &str) -> Option<bool> {
    roster.get(user).filter(|p| sight.sees(&p.link)).map(|p| p.state == SteamState::InGame)
}

/// Sans liaison Steam, pas d'inscription en équipe (spécification, liaison Steam).
pub async fn require_linked(ctx: &Ctx, guild_id: Id<GuildMarker>, user: &str, me: &str) -> ApiResult<()> {
    if links::link_of(&ctx.db, &guild_id.to_string(), user).await?.is_some() {
        return Ok(());
    }
    Err(ApiError::invalid(if user == me {
        "Lie d'abord ton compte Steam (bouton « Lier mon compte ») : sans liaison, pas d'inscription en équipe."
            .to_owned()
    } else {
        let name = Members::new(ctx, guild_id).get(user).name;
        format!("{name} n'a pas lié son compte Steam : pas d'inscription en équipe sans liaison.")
    }))
}

/// Personne visée par une écriture : soi-même, ou un autre membre du clan.
pub async fn require_target(ctx: &Ctx, session: &Session, guild_id: Id<GuildMarker>, user: &str) -> ApiResult<()> {
    if user == session.viewer.id.to_string() {
        require_rank(session, guild_id)
    } else {
        require_member(ctx, guild_id, parse_user(user)?).await
    }
}

// ---------------------------------------------------------------------------
// Liste

/// Ligne de la liste des membres. Les champs Steam sont `null` quand le compte
/// n'est pas lié ou qu'il est masqué à la personne connectée.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MemberRow {
    pub member: MemberRef,
    /// Lié ou non : connu du staff et du membre lui-même (`null` sinon, sauf
    /// compte visible).
    #[schema(required = true)]
    pub linked: Option<bool>,
    #[schema(required = true)]
    pub steam: Option<SteamAccount>,
    #[schema(required = true)]
    pub presence: Option<SteamPresence>,
    /// Temps de jeu des 7 derniers jours, en secondes.
    #[schema(required = true)]
    pub playtime_week: Option<i64>,
    /// Fin de la dernière session de jeu (ISO 8601 UTC), pour le filtre
    /// d'inactivité ; `null` si jamais vu en jeu, pas lié ou masqué.
    #[schema(required = true)]
    pub last_session_at: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MembersResponse {
    pub items: Vec<MemberRow>,
    /// La personne connectée voit tous les comptes, masqués compris, et qui n'est pas lié.
    pub staff: bool,
}

/// Membres du clan (rôle membre, lieutenant ou lead) connus du bot, plus les
/// membres liés.
pub(super) fn clan_members(
    ctx: &Ctx,
    guild_id: Id<GuildMarker>,
    roles: &crate::modules::permissions::Roles,
) -> BTreeSet<String> {
    let Some(ids) = ctx.cache.guild_members(guild_id) else {
        return BTreeSet::new();
    };
    ids.iter()
        .filter_map(|id| {
            let member = ctx.cache.member(guild_id, *id)?;
            let held: Vec<String> = member.roles().iter().map(ToString::to_string).collect();
            roles.in_group(&held).then(|| id.to_string())
        })
        .collect()
}

/// Membres du clan avec leur compte Steam, leur état et leur temps de jeu (`steam.voir`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/membres", tag = "membres", operation_id = "getMembers",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Membres, par nom", body = MembersResponse),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn list(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require(&guild, Perm::SteamVoir)?;
    let gid = guild_id.to_string();
    let sight = Sight::of(&session, guild_id);
    let roster = roster(&ctx, &gid).await?;
    let now = DbTime::now();
    let week = donnees::playtime_by_member(&ctx.db, &gid, DbTime(now.0 - days(WEEK_DAYS)), now).await?;
    let last = steam::stats::last_sessions(&ctx.db, &gid).await?;
    let roles = permissions::roles(&ctx.db, &gid).await?;
    let mut ids = clan_members(&ctx, guild_id, &roles);
    ids.extend(roster.keys().cloned());

    let members = Members::new(&ctx, guild_id);
    let mut items: Vec<MemberRow> = ids
        .into_iter()
        .map(|user| {
            let presence = roster.get(&user).filter(|p| sight.sees(&p.link));
            let linked =
                if presence.is_some() || sight.knows_link_of(&user) { Some(roster.contains_key(&user)) } else { None };
            MemberRow {
                linked,
                steam: presence.map(|p| SteamAccount::from(&p.link)),
                presence: presence.map(SteamPresence::from),
                playtime_week: presence.map(|_| week.get(&user).copied().unwrap_or(0)),
                last_session_at: presence.and_then(|_| last.get(&user).copied()).map(iso_db),
                member: members.get(&user),
            }
        })
        .collect();
    items.sort_by_cached_key(|row| (row.member.name.to_lowercase(), row.member.id.clone()));
    Ok(json(&MembersResponse { items, staff: sight.staff }))
}

// ---------------------------------------------------------------------------
// Fiche

/// Temps de jeu d'un jour de Paris.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DayPlaytime {
    /// Jour de Paris (`YYYY-MM-DD`).
    pub day: String,
    pub seconds: i64,
}

/// Place d'un membre dans une équipe d'un cycle en cours.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MemberTeam {
    pub team_id: String,
    pub name: String,
    #[schema(required = true)]
    pub color: Option<u32>,
    pub cycle_id: String,
    /// Serveur de jeu du cycle (`EU-0 1810`).
    pub server_id: String,
    pub role: super::equipes::TeamRole,
    pub captain: bool,
}

/// Dernier relevé du temps de jeu total sur Steam (une fois par jour).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SteamPlaytime {
    /// Minutes de jeu depuis toujours ; `null` si les détails de jeu sont privés.
    #[schema(required = true)]
    pub total_minutes: Option<i64>,
    /// Minutes de jeu sur les 2 dernières semaines ; `null` si privés.
    #[schema(required = true)]
    pub recent_minutes: Option<i64>,
    /// Steam ne renvoie rien : les détails de jeu du profil sont privés.
    pub private: bool,
    /// Date du relevé (ISO 8601 UTC).
    pub checked_at: String,
}

impl From<steam::playtime::Reading> for SteamPlaytime {
    fn from(reading: steam::playtime::Reading) -> Self {
        Self {
            total_minutes: reading.total_minutes,
            recent_minutes: reading.recent_minutes,
            private: reading.private,
            checked_at: iso_db(reading.checked_at),
        }
    }
}

/// Fiche d'un membre.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MemberSheet {
    pub member: MemberRef,
    pub linked: bool,
    #[schema(required = true)]
    pub steam: Option<SteamAccount>,
    #[schema(required = true)]
    pub presence: Option<SteamPresence>,
    /// Temps de jeu des 30 derniers jours, du plus ancien à aujourd'hui.
    pub playtime_by_day: Vec<DayPlaytime>,
    /// Temps total relevé sur Steam ; `null` : pas lié ou pas encore relevé.
    #[schema(required = true)]
    pub steam_playtime: Option<SteamPlaytime>,
    pub teams: Vec<MemberTeam>,
    /// Créneau horaire habituel (« 21 h - 1 h »).
    #[schema(required = true)]
    pub slot: Option<String>,
    /// C'est la fiche de la personne connectée.
    pub me: bool,
}

/// Fiche d'un membre : la sienne, ou une autre avec `membre.fiche`.
async fn sheet(ctx: &Ctx, session: &Session, guild_id: Id<GuildMarker>, user: &str) -> ApiResult<MemberSheet> {
    let gid = guild_id.to_string();
    let presence = links::roster(&ctx.db, &gid).await?.into_iter().find(|p| p.link.user_id == user);
    let today = DbTime::now().paris().date();
    let first = today - (i64::from(SHEET_DAYS) - 1).days();
    let days = donnees::playtime_by_day(&ctx.db, &gid, user, first, SHEET_DAYS).await?;
    let teams = donnees::teams_of(&ctx.db, &gid, user).await?;
    let slot = equipes::slots(&ctx.db, &gid).await?.remove(user);
    let steam_playtime = steam::playtime::reading(&ctx.db, &gid, user).await?.map(SteamPlaytime::from);
    Ok(MemberSheet {
        steam_playtime,
        member: Members::new(ctx, guild_id).get(user),
        linked: presence.is_some(),
        steam: presence.as_ref().map(|p| SteamAccount::from(&p.link)),
        presence: presence.as_ref().map(SteamPresence::from),
        playtime_by_day: days
            .into_iter()
            .map(|(day, seconds)| DayPlaytime { day: day.strftime("%Y-%m-%d").to_string(), seconds })
            .collect(),
        teams: teams
            .into_iter()
            .map(|t| MemberTeam {
                captain: t.captain_id == user,
                role: t.role.into(),
                team_id: t.team_id,
                name: t.name,
                color: t.color,
                cycle_id: t.cycle_id,
                server_id: t.server_id,
            })
            .collect(),
        slot,
        me: user == session.viewer.id.to_string(),
    })
}

/// Membre de l'adresse, que la personne connectée peut consulter.
fn sheet_target(session: &Session, guild: &str, user: &str) -> ApiResult<(Id<GuildMarker>, Id<UserMarker>)> {
    let guild_id = require_clan(session, guild)?;
    let user_id = parse_user(user)?;
    if user_id != session.viewer.id && !session.can(guild_id, Perm::MembreFiche) {
        return Err(session.denied(guild_id, Perm::MembreFiche));
    }
    Ok((guild_id, user_id))
}

/// Fiche d'un membre : la sienne pour tous, celle des autres avec `membre.fiche`.
#[utoipa::path(
    get, path = "/api/guilds/{guild}/membres/{user}", tag = "membres", operation_id = "getMemberSheet",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("user" = String, Path, description = "Identifiant Discord du membre"),
    ),
    responses(
        (status = 200, description = "Fiche", body = MemberSheet),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 422, description = "Membre invalide", body = super::ErrorBody),
    )
)]
pub async fn show(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, user)): Path<(String, String)>,
) -> ApiResult {
    let (guild_id, user_id) = sheet_target(&session, &guild, &user)?;
    Ok(json(&sheet(&ctx, &session, guild_id, &user_id.to_string()).await?))
}

// ---------------------------------------------------------------------------
// Compte Steam

/// Masquer ou montrer son compte Steam aux autres membres.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SteamVisibility {
    pub hidden: bool,
}

/// Masque ou montre son propre compte Steam aux autres membres (le staff le voit toujours).
#[utoipa::path(
    patch, path = "/api/guilds/{guild}/membres/{user}/steam", tag = "membres", operation_id = "setSteamHidden",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("user" = String, Path, description = "Identifiant Discord du membre (soi-même)"),
    ),
    request_body = SteamVisibility,
    responses(
        (status = 200, description = "Fiche à jour", body = MemberSheet),
        (status = 403, description = "Pas son propre compte", body = super::ErrorBody),
        (status = 404, description = "Aucun compte lié", body = super::ErrorBody),
    )
)]
pub async fn set_hidden(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, user)): Path<(String, String)>,
    JsonBody(body): JsonBody<SteamVisibility>,
) -> ApiResult {
    let guild_id = require_clan(&session, &guild)?;
    if parse_user(&user)? != session.viewer.id {
        return Err(ApiError::forbidden("Seul le membre lui-même peut masquer ou montrer son compte Steam."));
    }
    let me = session.viewer.id.to_string();
    if !links::set_hidden(&ctx.db, &guild_id.to_string(), &me, body.hidden).await? {
        return Err(ApiError::not_found("Aucun compte Steam lié."));
    }
    panneaux::refresh_in_background(&ctx, guild_id.to_string(), Panneau::Steam);
    Ok(json(&sheet(&ctx, &session, guild_id, &me).await?))
}

/// Délie un compte Steam : le sien, ou celui d'un autre avec `steam.lier_autrui`
/// (journal). Le temps de jeu enregistré est effacé.
#[utoipa::path(
    delete, path = "/api/guilds/{guild}/membres/{user}/steam", tag = "membres", operation_id = "unlinkSteam",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("user" = String, Path, description = "Identifiant Discord du membre"),
    ),
    responses(
        (status = 204, description = "Compte délié"),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Aucun compte lié", body = super::ErrorBody),
    )
)]
pub async fn unlink(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, user)): Path<(String, String)>,
) -> ApiResult {
    // Se délier reste possible sans rang : rien n'est enregistré, tout est effacé.
    let guild_id = session.member_of(&guild)?;
    let user_id = parse_user(&user)?;
    let for_other = user_id != session.viewer.id;
    if for_other && !session.can(guild_id, Perm::SteamLierAutrui) {
        return Err(session.denied(guild_id, Perm::SteamLierAutrui));
    }
    let user = user_id.to_string();
    if !links::unlink(&ctx.db, &guild_id.to_string(), &user).await? {
        return Err(ApiError::not_found("Aucun compte Steam lié."));
    }
    if for_other {
        let entry = Entry::new(Action::SteamUnlinkFor, Some(user.clone()), format!("Compte Steam de <@{user}> délié"));
        record(&ctx, &session, guild_id, entry).await;
    }
    panneaux::refresh_in_background(&ctx, guild_id.to_string(), Panneau::Steam);
    Ok(no_content())
}

/// Compte Steam à lier pour un membre, en secours.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SteamLinkRequest {
    /// Adresse du profil, SteamID64, code ami ou nom personnalisé.
    pub profile: String,
}

/// SteamID64 d'une saisie ; un nom personnalisé se résout auprès de Steam.
async fn resolve_profile(ctx: &Ctx, raw: &str) -> ApiResult<String> {
    const UNREADABLE: &str =
        "Profil Steam illisible : donne l'adresse du profil, le SteamID64 (17 chiffres) ou le code ami.";
    match steam::parse_profile(raw) {
        Some(ProfileRef::Id(id)) => Ok(id),
        Some(ProfileRef::Vanity(name)) => {
            let Some(key) = ctx.config.steam_api_key.as_deref() else {
                return Err(ApiError::invalid(
                    "Nom personnalisé illisible sans clé d'API Steam : donne l'adresse /profiles/… ou le SteamID64.",
                ));
            };
            match steam::api::resolve_vanity(key, &name).await {
                Ok(Some(id)) => Ok(id),
                Ok(None) => Err(ApiError::invalid(format!("Aucun profil Steam ne s'appelle « {name} »."))),
                Err(error) => {
                    tracing::warn!(?error, "résolution d'un nom Steam");
                    Err(ApiError::new(StatusCode::BAD_GATEWAY, "Steam ne répond pas : réessaie dans un instant."))
                }
            }
        }
        None => Err(ApiError::invalid(UNREADABLE)),
    }
}

/// Lie un compte Steam pour un membre, en secours (`steam.lier_autrui`, journal) :
/// la liaison n'est pas prouvée. La voie normale est la connexion Steam du membre.
#[utoipa::path(
    put, path = "/api/guilds/{guild}/membres/{user}/steam", tag = "membres", operation_id = "linkSteamFor",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("user" = String, Path, description = "Identifiant Discord du membre"),
    ),
    request_body = SteamLinkRequest,
    responses(
        (status = 200, description = "Fiche à jour", body = MemberSheet),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 409, description = "Compte déjà lié à un autre membre", body = super::ErrorBody),
        (status = 422, description = "Profil illisible, ou membre hors du clan", body = super::ErrorBody),
    )
)]
pub async fn link_for(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, user)): Path<(String, String)>,
    JsonBody(body): JsonBody<SteamLinkRequest>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::SteamLierAutrui)?;
    let user_id = parse_user(&user)?;
    let user = user_id.to_string();
    require_target(&ctx, &session, guild_id, &user).await?;
    let steam_id = resolve_profile(&ctx, &body.profile).await?;
    let (gid, by) = (guild_id.to_string(), session.viewer.id.to_string());
    let new = links::NewLink { guild: &gid, user: &user, steam_id: &steam_id, verified: false, by: &by };
    if let links::LinkOutcome::TakenBy(holder) = links::link(&ctx.db, new).await? {
        let name = Members::new(&ctx, guild_id).get(&holder).name;
        return Err(ApiError::new(StatusCode::CONFLICT, format!("Ce compte Steam est déjà lié à {name}.")));
    }
    let details = format!("Compte Steam {} lié à <@{user}>", steam::profile_url(&steam_id));
    record(&ctx, &session, guild_id, Entry::new(Action::SteamLinkFor, Some(user.clone()), details)).await;
    panneaux::refresh_in_background(&ctx, guild_id.to_string(), Panneau::Steam);
    Ok(json(&sheet(&ctx, &session, guild_id, &user).await?))
}

// ---------------------------------------------------------------------------
// Créneau

/// Créneau horaire habituel ; vide : le retirer.
#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SlotUpdate {
    /// Texte libre court (40 caractères au plus) : « 21 h - 1 h ».
    pub slot: String,
}

/// Fixe son créneau horaire habituel (celui d'un autre : `equipe.gerer`).
#[utoipa::path(
    put, path = "/api/guilds/{guild}/membres/{user}/creneau", tag = "membres", operation_id = "setMemberSlot",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("user" = String, Path, description = "Identifiant Discord du membre"),
    ),
    request_body = SlotUpdate,
    responses(
        (status = 200, description = "Fiche à jour", body = MemberSheet),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 422, description = "Créneau trop long, ou membre hors du clan", body = super::ErrorBody),
    )
)]
pub async fn set_slot(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, user)): Path<(String, String)>,
    JsonBody(body): JsonBody<SlotUpdate>,
) -> ApiResult {
    let guild_id = require_clan(&session, &guild)?;
    let user_id = parse_user(&user)?;
    let for_other = user_id != session.viewer.id;
    if for_other && !session.can(guild_id, Perm::EquipeGerer) {
        return Err(session.denied(guild_id, Perm::EquipeGerer));
    }
    let user = user_id.to_string();
    require_target(&ctx, &session, guild_id, &user).await?;
    if !equipes::set_slot(&ctx.db, &guild_id.to_string(), &user, &body.slot).await? {
        return Err(ApiError::invalid(format!("Créneau trop long ({} caractères au plus).", equipes::SLOT_MAX)));
    }
    if for_other {
        let details = format!("Créneau de <@{user}> : {}", body.slot.trim());
        record(&ctx, &session, guild_id, Entry::new(Action::TeamEdit, Some(user.clone()), details)).await;
    }
    panneaux::refresh_in_background(&ctx, guild_id.to_string(), Panneau::Equipes);
    Ok(json(&sheet(&ctx, &session, guild_id, &user).await?))
}

impl From<Role> for super::equipes::TeamRole {
    fn from(role: Role) -> Self {
        match role {
            Role::Titulaire => Self::Titulaire,
            Role::Remplacant => Self::Remplacant,
        }
    }
}
