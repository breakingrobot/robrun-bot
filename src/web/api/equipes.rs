//! Équipes d'un cycle : tableau avec réserve et créneaux, création,
//! inscriptions, capitaine, réserve, complétion automatique, reconduction.
//!
//! Sans compte Steam lié, pas d'inscription. Le capitaine gère son équipe
//! seulement (inviter, retirer, renommer, nommer, reconduire) ; le staff
//! (`equipe.gerer`) gère toutes les équipes, et ses actions sont journalisées.

use super::{
    ApiError, ApiResult, JsonBody, MemberRef, Members, Session,
    clan::{Sight, record, require_clan},
    created,
    cycles::{self, CycleSummary},
    json, membres, parse_user,
};
use crate::{
    context::{Context, Ctx},
    modules::{
        audit::{Action, Entry},
        equipes::service::{self as equipes, Created, Edited, Joined, Left, NewTeam, Renewed, Role, Team},
        panneaux::{self, Salons},
        permissions::Perm,
        steam::service::Presence,
    },
    util::time::DbTime,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use twilight_model::id::{Id, marker::GuildMarker};
use utoipa::ToSchema;

/// Place d'un membre dans une équipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum TeamRole {
    /// Une des 3 places du trio.
    Titulaire,
    /// Remplaçant, sans limite de nombre.
    Remplacant,
}

impl From<TeamRole> for Role {
    fn from(role: TeamRole) -> Self {
        match role {
            TeamRole::Titulaire => Self::Titulaire,
            TeamRole::Remplacant => Self::Remplacant,
        }
    }
}

/// Membre d'une équipe ou de la réserve.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeamMemberView {
    pub member: MemberRef,
    /// Créneau horaire habituel.
    #[schema(required = true)]
    pub slot: Option<String>,
    /// En jeu en ce moment ; `null` : compte Steam non lié, ou masqué à la personne connectée.
    #[schema(required = true)]
    pub in_game: Option<bool>,
}

/// Équipe d'un cycle.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeamView {
    pub id: String,
    pub cycle_id: String,
    pub name: String,
    /// Couleur (`0xRRGGBB` en entier).
    #[schema(required = true)]
    pub color: Option<u32>,
    pub captain: MemberRef,
    /// Le trio : 3 places au plus, par ancienneté.
    pub titulaires: Vec<TeamMemberView>,
    pub remplacants: Vec<TeamMemberView>,
    /// Les 3 places de titulaire sont prises.
    pub full: bool,
    /// Trois membres de l'équipe en jeu, remplaçants compris (selon ce que la personne connectée voit).
    pub trio_in_game: bool,
    /// La personne connectée peut gérer l'équipe (capitaine, ou `equipe.gerer`).
    pub can_manage: bool,
}

/// Ce qu'il faut pour présenter des équipes : noms, créneaux, état en jeu,
/// droits de la personne connectée.
pub struct Lookup<'a> {
    members: Members<'a>,
    roster: HashMap<String, Presence>,
    slots: HashMap<String, String>,
    sight: Sight,
    manage_all: bool,
}

impl<'a> Lookup<'a> {
    pub async fn load(
        ctx: &'a Ctx,
        session: &Session,
        guild_id: Id<GuildMarker>,
        sight: Sight,
    ) -> anyhow::Result<Self> {
        let gid = guild_id.to_string();
        Ok(Self {
            members: Members::new(ctx, guild_id),
            roster: membres::roster(ctx, &gid).await?,
            slots: equipes::slots(&ctx.db, &gid).await?,
            sight,
            manage_all: session.can(guild_id, Perm::EquipeGerer),
        })
    }

    pub fn in_game(&self, user: &str) -> Option<bool> {
        membres::in_game(&self.roster, &self.sight, user)
    }

    pub fn member(&self, user: &str) -> TeamMemberView {
        TeamMemberView {
            member: self.members.get(user),
            slot: self.slots.get(user).cloned(),
            in_game: self.in_game(user),
        }
    }

    pub fn team(&self, team: Team) -> TeamView {
        let (titulaires, remplacants): (Vec<_>, Vec<_>) = team.members.iter().partition(|m| m.role == Role::Titulaire);
        let titulaires: Vec<TeamMemberView> = titulaires.iter().map(|m| self.member(&m.user_id)).collect();
        let remplacants: Vec<TeamMemberView> = remplacants.iter().map(|m| self.member(&m.user_id)).collect();
        let full = titulaires.len() as i64 >= equipes::TITULAIRES_MAX;
        // Même règle que l'accueil et le panneau Discord : trois membres en jeu, remplaçants compris.
        let playing = titulaires.iter().chain(&remplacants).filter(|m| m.in_game == Some(true)).count();
        TeamView {
            trio_in_game: playing >= crate::modules::steam::panel::TRIO,
            full,
            titulaires,
            remplacants,
            captain: self.members.get(&team.captain_id),
            can_manage: self.manage_all || team.captain_id == self.sight.me,
            id: team.id,
            cycle_id: team.cycle_id,
            name: team.name,
            color: team.color,
        }
    }
}

// ---------------------------------------------------------------------------
// Tableau

/// Situation de la personne connectée dans le cycle.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MyBoard {
    /// Compte Steam lié : condition pour s'inscrire.
    pub linked: bool,
    /// Équipe dont elle est titulaire.
    #[schema(required = true)]
    pub titulaire_of: Option<String>,
    /// Équipes dont elle est remplaçante.
    pub remplacant_of: Vec<String>,
    pub in_reserve: bool,
    #[schema(required = true)]
    pub slot: Option<String>,
}

/// Tableau des équipes d'un cycle.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    pub cycle: CycleSummary,
    /// Équipes dans l'ordre de leur création.
    pub teams: Vec<TeamView>,
    /// Réserve du clan, le plus ancien d'abord.
    pub reserve: Vec<TeamMemberView>,
    pub me: MyBoard,
    /// La personne connectée gère toutes les équipes (`equipe.gerer`).
    pub can_manage_all: bool,
}

async fn board(ctx: &Ctx, session: &Session, guild_id: Id<GuildMarker>, cycle_id: &str) -> ApiResult<Board> {
    let gid = guild_id.to_string();
    let cycle = cycles::find(ctx, guild_id, cycle_id).await?;
    let lookup = Lookup::load(ctx, session, guild_id, Sight::of(session, guild_id)).await?;
    let teams = equipes::board(&ctx.db, &gid, &cycle.id).await?;
    let reserve = equipes::reserve(&ctx.db, &gid, &cycle.id).await?;
    let me = session.viewer.id.to_string();
    let mine = |role: Role| {
        teams
            .iter()
            .filter(|t| t.members.iter().any(|m| m.user_id == me && m.role == role))
            .map(|t| t.id.clone())
            .collect::<Vec<_>>()
    };
    let my_board = MyBoard {
        linked: lookup.roster.contains_key(&me),
        titulaire_of: mine(Role::Titulaire).into_iter().next(),
        remplacant_of: mine(Role::Remplacant),
        in_reserve: reserve.contains(&me),
        slot: lookup.slots.get(&me).cloned(),
    };
    Ok(Board {
        cycle: cycles::summary(&cycle, DbTime::now()),
        reserve: reserve.iter().map(|user| lookup.member(user)).collect(),
        can_manage_all: lookup.manage_all,
        teams: teams.into_iter().map(|t| lookup.team(t)).collect(),
        me: my_board,
    })
}

/// Tableau des équipes d'un cycle, avec la réserve et les créneaux (membres du clan).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/cycles/{cycle}/equipes", tag = "equipes", operation_id = "getTeamBoard",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("cycle" = String, Path, description = "Identifiant du cycle"),
    ),
    responses(
        (status = 200, description = "Tableau", body = Board),
        (status = 403, description = "Hors du clan", body = super::ErrorBody),
        (status = 404, description = "Cycle introuvable", body = super::ErrorBody),
    )
)]
pub async fn show(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, cycle)): Path<(String, String)>,
) -> ApiResult {
    let guild_id = require_clan(&session, &guild)?;
    Ok(json(&board(&ctx, &session, guild_id, &cycle).await?))
}

// ---------------------------------------------------------------------------
// Aides des écritures

fn conflict(message: impl Into<String>) -> ApiError {
    ApiError::new(StatusCode::CONFLICT, message)
}

/// Couleur `0xRRGGBB`.
fn color(raw: Option<u32>) -> ApiResult<Option<u32>> {
    match raw {
        Some(color) if color > 0xFF_FFFF => Err(ApiError::invalid("Couleur invalide : 0xRRGGBB attendu.")),
        other => Ok(other),
    }
}

fn bad_name() -> ApiError {
    ApiError::invalid(format!("Nom d'équipe vide ou trop long ({} caractères au plus).", equipes::NAME_MAX))
}

/// Équipe de l'adresse, sur ce serveur Discord.
async fn find_team(ctx: &Ctx, guild_id: Id<GuildMarker>, id: &str) -> ApiResult<Team> {
    equipes::team(&ctx.db, &guild_id.to_string(), id.trim())
        .await?
        .ok_or_else(|| ApiError::not_found("Équipe introuvable."))
}

/// Qui agit sur une équipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Authority {
    Captain,
    /// `equipe.gerer` sans être capitaine : journalisé.
    Staff,
}

/// Capitaine de l'équipe, ou `equipe.gerer`.
fn manage(session: &Session, guild_id: Id<GuildMarker>, team: &Team) -> ApiResult<Authority> {
    if team.captain_id == session.viewer.id.to_string() {
        Ok(Authority::Captain)
    } else if session.can(guild_id, Perm::EquipeGerer) {
        Ok(Authority::Staff)
    } else {
        Err(ApiError::forbidden("Réservé au capitaine de cette équipe et au staff (« equipe.gerer »)."))
    }
}

/// Après une écriture : salons d'équipe, panneaux Discord et direct (en tâche
/// de fond), puis le tableau à jour.
async fn done(
    ctx: &Context,
    session: &Session,
    guild_id: Id<GuildMarker>,
    cycle_id: &str,
    follow: Salons,
) -> ApiResult<Board> {
    panneaux::after_site_write(ctx, guild_id.to_string(), follow);
    board(ctx, session, guild_id, cycle_id).await
}

/// Membre visé : soi-même par défaut.
fn target(session: &Session, user: Option<&str>) -> ApiResult<String> {
    match user.map(str::trim).filter(|u| !u.is_empty()) {
        Some(user) => Ok(parse_user(user)?.to_string()),
        None => Ok(session.viewer.id.to_string()),
    }
}

// ---------------------------------------------------------------------------
// Écritures

/// Équipe à fonder : la personne connectée en est titulaire et capitaine.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeamCreate {
    /// 32 caractères au plus, unique dans le cycle.
    pub name: String,
    /// Couleur `0xRRGGBB` en entier.
    pub color: Option<u32>,
}

/// Fonde une équipe dans un cycle en cours (`equipe.rejoindre`, compte Steam lié).
#[utoipa::path(
    post, path = "/api/guilds/{guild}/cycles/{cycle}/equipes", tag = "equipes", operation_id = "createTeam",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("cycle" = String, Path, description = "Identifiant du cycle"),
    ),
    request_body = TeamCreate,
    responses(
        (status = 201, description = "Tableau à jour", body = Board),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Pas de cycle en cours avec cet identifiant", body = super::ErrorBody),
        (status = 409, description = "Nom pris, ou déjà titulaire ailleurs", body = super::ErrorBody),
        (status = 422, description = "Nom ou couleur invalide, compte Steam non lié", body = super::ErrorBody),
    )
)]
pub async fn create(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, cycle)): Path<(String, String)>,
    JsonBody(body): JsonBody<TeamCreate>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::EquipeRejoindre)?;
    let me = session.viewer.id.to_string();
    membres::require_target(&ctx, &session, guild_id, &me).await?;
    membres::require_linked(&ctx, guild_id, &me, &me).await?;
    let gid = guild_id.to_string();
    let new =
        NewTeam { guild: &gid, cycle_id: cycle.trim(), name: &body.name, color: color(body.color)?, captain: &me };
    match equipes::create(&ctx.db, new, DbTime::now()).await? {
        Created::Team(team) => {
            Ok(created(&done(&ctx, &session, guild_id, &team.cycle_id, Salons::Suivre(vec![team.id.clone()])).await?))
        }
        Created::BadName => Err(bad_name()),
        Created::NameTaken => Err(conflict("Une équipe de ce cycle porte déjà ce nom.")),
        Created::AlreadyTitulaire => {
            Err(conflict("Tu es déjà titulaire d'une équipe de ce cycle : quitte-la d'abord."))
        }
        Created::NoCycle => Err(ApiError::not_found("Pas de cycle en cours avec cet identifiant.")),
    }
}

/// Inscription dans une équipe.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeamJoin {
    pub role: TeamRole,
    /// Membre à inscrire (capitaine de l'équipe ou `equipe.gerer`) ; absent : soi-même.
    pub user_id: Option<String>,
}

/// Rejoint une équipe comme titulaire ou remplaçant, ou y change de place
/// (`equipe.rejoindre`). Inscrire un autre membre : capitaine de l'équipe, ou
/// `equipe.gerer` (journal). Compte Steam lié obligatoire.
#[utoipa::path(
    post, path = "/api/guilds/{guild}/equipes/{team}/membres", tag = "equipes", operation_id = "joinTeam",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("team" = String, Path, description = "Identifiant de l'équipe"),
    ),
    request_body = TeamJoin,
    responses(
        (status = 200, description = "Tableau à jour", body = Board),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Équipe introuvable ou cycle clos", body = super::ErrorBody),
        (status = 409, description = "Trio complet, ou déjà titulaire ailleurs", body = super::ErrorBody),
        (status = 422, description = "Compte Steam non lié, ou membre hors du clan", body = super::ErrorBody),
    )
)]
pub async fn join(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, team)): Path<(String, String)>,
    JsonBody(body): JsonBody<TeamJoin>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::EquipeRejoindre)?;
    let team = find_team(&ctx, guild_id, &team).await?;
    let me = session.viewer.id.to_string();
    let user = target(&session, body.user_id.as_deref())?;
    let authority = if user == me { None } else { Some(manage(&session, guild_id, &team)?) };
    membres::require_target(&ctx, &session, guild_id, &user).await?;
    membres::require_linked(&ctx, guild_id, &user, &me).await?;
    let gid = guild_id.to_string();
    match equipes::join(&ctx.db, &gid, &team.id, &user, body.role.into(), DbTime::now()).await? {
        Joined::Added => {}
        Joined::Full => return Err(conflict("Les trois places de titulaire sont prises : rejoins-la en remplaçant.")),
        Joined::AlreadyTitulaire => {
            return Err(conflict(if user == me {
                "Tu es déjà titulaire d'une équipe de ce cycle : rejoins celle-ci en remplaçant.".to_owned()
            } else {
                format!("{} est déjà titulaire d'une équipe de ce cycle.", Members::new(&ctx, guild_id).get(&user).name)
            }));
        }
        Joined::NoTeam => return Err(ApiError::not_found("Équipe introuvable, ou son cycle est clos.")),
    }
    if authority == Some(Authority::Staff) {
        let place = match body.role {
            TeamRole::Titulaire => "titulaire",
            TeamRole::Remplacant => "remplaçant",
        };
        let details = format!("**{}** — <@{user}> inscrit {place}", team.name);
        record(&ctx, &session, guild_id, Entry::new(Action::TeamEdit, Some(user.clone()), details)).await;
    }
    Ok(json(&done(&ctx, &session, guild_id, &team.cycle_id, Salons::Suivre(vec![team.id.clone()])).await?))
}

/// Quitte une équipe, ou en retire un membre (capitaine de l'équipe, ou
/// `equipe.gerer`, journal). Le capitaine qui part laisse sa place au plus
/// ancien titulaire ; le dernier membre parti, l'équipe est supprimée.
#[utoipa::path(
    delete, path = "/api/guilds/{guild}/equipes/{team}/membres/{user}", tag = "equipes", operation_id = "leaveTeam",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("team" = String, Path, description = "Identifiant de l'équipe"),
        ("user" = String, Path, description = "Identifiant Discord du membre"),
    ),
    responses(
        (status = 200, description = "Tableau à jour", body = Board),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Pas dans cette équipe, ou cycle clos", body = super::ErrorBody),
    )
)]
pub async fn leave(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, team, user)): Path<(String, String, String)>,
) -> ApiResult {
    let guild_id = require_clan(&session, &guild)?;
    let team = find_team(&ctx, guild_id, &team).await?;
    let user = parse_user(&user)?.to_string();
    let authority = if user == session.viewer.id.to_string() { None } else { Some(manage(&session, guild_id, &team)?) };
    let gid = guild_id.to_string();
    let follow = match equipes::leave(&ctx.db, &gid, &team.id, &user).await? {
        Left::NotMember => {
            return Err(ApiError::not_found("Ce membre n'est pas dans cette équipe, ou son cycle est clos."));
        }
        // Dernier membre parti : l'équipe a disparu avec ses salons.
        Left::Disbanded(gone) => Salons::Retirer(gone),
        Left::Removed | Left::CaptainNow(_) => Salons::Suivre(vec![team.id.clone()]),
    };
    if authority == Some(Authority::Staff) {
        let details = format!("**{}** — <@{user}> retiré", team.name);
        record(&ctx, &session, guild_id, Entry::new(Action::TeamEdit, Some(user.clone()), details)).await;
    }
    Ok(json(&done(&ctx, &session, guild_id, &team.cycle_id, follow).await?))
}

/// Nom et couleur d'une équipe.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeamEdit {
    pub name: String,
    /// `null` : pas de couleur.
    pub color: Option<u32>,
}

/// Renomme une équipe et change sa couleur (capitaine, ou `equipe.gerer`, journal).
#[utoipa::path(
    patch, path = "/api/guilds/{guild}/equipes/{team}", tag = "equipes", operation_id = "editTeam",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("team" = String, Path, description = "Identifiant de l'équipe"),
    ),
    request_body = TeamEdit,
    responses(
        (status = 200, description = "Tableau à jour", body = Board),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Équipe introuvable ou cycle clos", body = super::ErrorBody),
        (status = 409, description = "Nom pris", body = super::ErrorBody),
        (status = 422, description = "Nom ou couleur invalide", body = super::ErrorBody),
    )
)]
pub async fn edit(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, team)): Path<(String, String)>,
    JsonBody(body): JsonBody<TeamEdit>,
) -> ApiResult {
    let guild_id = require_clan(&session, &guild)?;
    let team = find_team(&ctx, guild_id, &team).await?;
    let authority = manage(&session, guild_id, &team)?;
    let gid = guild_id.to_string();
    match equipes::edit(&ctx.db, &gid, &team.id, &body.name, color(body.color)?).await? {
        Edited::Done => {}
        Edited::BadName => return Err(bad_name()),
        Edited::NameTaken => return Err(conflict("Une équipe de ce cycle porte déjà ce nom.")),
        Edited::NoTeam => return Err(ApiError::not_found("Équipe introuvable, ou son cycle est clos.")),
    }
    if authority == Authority::Staff {
        let details = format!("**{}** renommée « {} »", team.name, body.name.trim());
        record(&ctx, &session, guild_id, Entry::new(Action::TeamEdit, None, details)).await;
    }
    Ok(json(&done(&ctx, &session, guild_id, &team.cycle_id, Salons::Suivre(vec![team.id.clone()])).await?))
}

/// Nouveau capitaine, membre de l'équipe.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CaptainUpdate {
    pub user_id: String,
}

/// Nomme capitaine un membre de l'équipe (capitaine, ou `equipe.gerer`, journal).
#[utoipa::path(
    put, path = "/api/guilds/{guild}/equipes/{team}/capitaine", tag = "equipes", operation_id = "setTeamCaptain",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("team" = String, Path, description = "Identifiant de l'équipe"),
    ),
    request_body = CaptainUpdate,
    responses(
        (status = 200, description = "Tableau à jour", body = Board),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Équipe introuvable", body = super::ErrorBody),
        (status = 422, description = "Pas membre de l'équipe, ou cycle clos", body = super::ErrorBody),
    )
)]
pub async fn set_captain(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, team)): Path<(String, String)>,
    JsonBody(body): JsonBody<CaptainUpdate>,
) -> ApiResult {
    let guild_id = require_clan(&session, &guild)?;
    let team = find_team(&ctx, guild_id, &team).await?;
    let authority = manage(&session, guild_id, &team)?;
    let user = parse_user(&body.user_id)?.to_string();
    if !equipes::set_captain(&ctx.db, &guild_id.to_string(), &team.id, &user).await? {
        return Err(ApiError::invalid("Le capitaine doit être membre de l'équipe, dans un cycle en cours."));
    }
    if authority == Authority::Staff {
        let details = format!("**{}** — <@{user}> nommé capitaine", team.name);
        record(&ctx, &session, guild_id, Entry::new(Action::TeamEdit, Some(user.clone()), details)).await;
    }
    Ok(json(&done(&ctx, &session, guild_id, &team.cycle_id, Salons::Suivre(vec![team.id.clone()])).await?))
}

/// Supprime une équipe et ses inscriptions (`equipe.gerer`, journal).
#[utoipa::path(
    delete, path = "/api/guilds/{guild}/equipes/{team}", tag = "equipes", operation_id = "deleteTeam",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("team" = String, Path, description = "Identifiant de l'équipe"),
    ),
    responses(
        (status = 200, description = "Tableau à jour", body = Board),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Équipe introuvable", body = super::ErrorBody),
    )
)]
pub async fn delete(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, team)): Path<(String, String)>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::EquipeGerer)?;
    let Some(gone) = equipes::delete(&ctx.db, &guild_id.to_string(), team.trim()).await? else {
        return Err(ApiError::not_found("Équipe introuvable."));
    };
    record(&ctx, &session, guild_id, Entry::new(Action::TeamDelete, None, format!("**{}** supprimée", gone.name)))
        .await;
    Ok(json(&done(&ctx, &session, guild_id, &gone.cycle_id.clone(), Salons::Retirer(gone)).await?))
}

/// Cycle où reconduire l'équipe.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeamRenew {
    pub cycle_id: String,
}

/// Reconduit une équipe dans un autre cycle en cours : même nom, couleur,
/// capitaine et membres (capitaine, ou `equipe.gerer` ; journal).
#[utoipa::path(
    post, path = "/api/guilds/{guild}/equipes/{team}/reconduction", tag = "equipes", operation_id = "renewTeam",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("team" = String, Path, description = "Identifiant de l'équipe à reconduire"),
    ),
    request_body = TeamRenew,
    responses(
        (status = 201, description = "Tableau du cycle visé", body = Board),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Équipe ou cycle introuvable", body = super::ErrorBody),
        (status = 409, description = "Déjà reconduite (nom pris)", body = super::ErrorBody),
    )
)]
pub async fn renew(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, team)): Path<(String, String)>,
    JsonBody(body): JsonBody<TeamRenew>,
) -> ApiResult {
    let guild_id = require_clan(&session, &guild)?;
    let team = find_team(&ctx, guild_id, &team).await?;
    manage(&session, guild_id, &team)?;
    let to = body.cycle_id.trim();
    if to == team.cycle_id {
        return Err(ApiError::invalid("Choisis un autre cycle que celui de l'équipe."));
    }
    match equipes::renew(&ctx.db, &guild_id.to_string(), &team.id, to, DbTime::now()).await? {
        Renewed::Team(renewed) => {
            let details = format!("**{}** reconduite", renewed.name);
            record(&ctx, &session, guild_id, Entry::new(Action::TeamRenew, None, details)).await;
            Ok(created(
                &done(&ctx, &session, guild_id, &renewed.cycle_id, Salons::Suivre(vec![renewed.id.clone()])).await?,
            ))
        }
        Renewed::NameTaken => Err(conflict("Le cycle visé a déjà une équipe de ce nom (déjà reconduite ?).")),
        Renewed::NoTeam => Err(ApiError::not_found("Équipe introuvable.")),
        Renewed::NoCycle => Err(ApiError::not_found("Pas de cycle en cours avec cet identifiant.")),
    }
}

/// Inscription à la réserve.
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct ReserveJoin {
    /// Membre à inscrire (`equipe.gerer`) ; absent : soi-même.
    pub user_id: Option<String>,
}

/// S'inscrit à la réserve d'un cycle en cours (`equipe.rejoindre`, compte Steam
/// lié) ; un autre membre : `equipe.gerer`.
#[utoipa::path(
    post, path = "/api/guilds/{guild}/cycles/{cycle}/reserve", tag = "equipes", operation_id = "joinReserve",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("cycle" = String, Path, description = "Identifiant du cycle"),
    ),
    request_body = ReserveJoin,
    responses(
        (status = 200, description = "Tableau à jour", body = Board),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Cycle introuvable", body = super::ErrorBody),
        (status = 409, description = "Déjà titulaire, ou cycle clos", body = super::ErrorBody),
        (status = 422, description = "Compte Steam non lié, ou membre hors du clan", body = super::ErrorBody),
    )
)]
pub async fn reserve_join(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, cycle)): Path<(String, String)>,
    JsonBody(body): JsonBody<ReserveJoin>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::EquipeRejoindre)?;
    let cycle = cycles::find(&ctx, guild_id, &cycle).await?;
    let me = session.viewer.id.to_string();
    let user = target(&session, body.user_id.as_deref())?;
    if user != me && !session.can(guild_id, Perm::EquipeGerer) {
        return Err(session.denied(guild_id, Perm::EquipeGerer));
    }
    membres::require_target(&ctx, &session, guild_id, &user).await?;
    membres::require_linked(&ctx, guild_id, &user, &me).await?;
    if !equipes::reserve_join(&ctx.db, &guild_id.to_string(), &cycle.id, &user, DbTime::now()).await? {
        return Err(conflict("Inscription impossible : déjà titulaire d'une équipe, ou cycle clos."));
    }
    if user != me {
        let details = format!("<@{user}> inscrit à la réserve ({})", cycle.server_id);
        record(&ctx, &session, guild_id, Entry::new(Action::TeamEdit, Some(user.clone()), details)).await;
    }
    Ok(json(&done(&ctx, &session, guild_id, &cycle.id, Salons::Aucun).await?))
}

/// Quitte la réserve d'un cycle ; un autre membre : `equipe.gerer`.
#[utoipa::path(
    delete, path = "/api/guilds/{guild}/cycles/{cycle}/reserve/{user}", tag = "equipes", operation_id = "leaveReserve",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("cycle" = String, Path, description = "Identifiant du cycle"),
        ("user" = String, Path, description = "Identifiant Discord du membre"),
    ),
    responses(
        (status = 200, description = "Tableau à jour", body = Board),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Pas dans la réserve", body = super::ErrorBody),
    )
)]
pub async fn reserve_leave(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, cycle, user)): Path<(String, String, String)>,
) -> ApiResult {
    let guild_id = require_clan(&session, &guild)?;
    let cycle = cycles::find(&ctx, guild_id, &cycle).await?;
    let user = parse_user(&user)?.to_string();
    let for_other = user != session.viewer.id.to_string();
    if for_other && !session.can(guild_id, Perm::EquipeGerer) {
        return Err(session.denied(guild_id, Perm::EquipeGerer));
    }
    if !equipes::reserve_leave(&ctx.db, &guild_id.to_string(), &cycle.id, &user).await? {
        return Err(ApiError::not_found("Ce membre n'est pas dans la réserve de ce cycle."));
    }
    if for_other {
        let details = format!("<@{user}> retiré de la réserve ({})", cycle.server_id);
        record(&ctx, &session, guild_id, Entry::new(Action::TeamEdit, Some(user.clone()), details)).await;
    }
    Ok(json(&done(&ctx, &session, guild_id, &cycle.id, Salons::Aucun).await?))
}

/// Places la réserve sur les places de titulaire libres (`equipe.gerer`, journal).
#[utoipa::path(
    post, path = "/api/guilds/{guild}/cycles/{cycle}/completion", tag = "equipes", operation_id = "autofillTeams",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("cycle" = String, Path, description = "Identifiant du cycle"),
    ),
    responses(
        (status = 200, description = "Tableau à jour", body = Board),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Cycle introuvable", body = super::ErrorBody),
        (status = 409, description = "Cycle clos", body = super::ErrorBody),
    )
)]
pub async fn autofill(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, cycle)): Path<(String, String)>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::EquipeGerer)?;
    let cycle = cycles::find(&ctx, guild_id, &cycle).await?;
    if cycle.closed_at.is_some() {
        return Err(conflict("Ce cycle est clos."));
    }
    let placed = equipes::autofill(&ctx.db, &guild_id.to_string(), &cycle.id, DbTime::now()).await?;
    if !placed.is_empty() {
        let who: Vec<String> = placed.iter().map(|(_, user)| format!("<@{user}>")).collect();
        let details = format!("{} — {} placé(s) : {}", cycle.server_id, placed.len(), who.join(", "));
        record(&ctx, &session, guild_id, Entry::new(Action::TeamAutofill, None, details)).await;
    }
    let mut teams: Vec<String> = placed.into_iter().map(|(team, _)| team).collect();
    teams.sort();
    teams.dedup();
    Ok(json(&done(&ctx, &session, guild_id, &cycle.id, Salons::Suivre(teams)).await?))
}
