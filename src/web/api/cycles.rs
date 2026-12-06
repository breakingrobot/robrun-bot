//! Cycles : en cours et archive, détail d'un cycle, ouverture, wipe, clôture,
//! objectifs du jour et vote du prochain serveur de jeu.
//!
//! L'ouverture exige une heure saisie (ouverture ou wipe) : l'estimation de
//! ROB RUN Status n'est proposée que sur Discord.

use super::{
    ApiError, ApiQuery, ApiResult, JsonBody, MemberRef, Members, Page, Session, clamp_page,
    clan::{Sight, record, require_clan, require_rank},
    created, donnees,
    equipes::{Lookup, TeamView},
    iso_db, json, membres, page_number,
};
use crate::{
    context::{Context, Ctx},
    modules::{
        audit::{Action, Entry},
        cycle::{
            self,
            CYCLE_DAYS,
            input::NAME_MAX,
            // Longueur maximale d'un objectif : celle de la commande Discord et du panneau.
            panel::GOAL_MAX,
            service::{self as cycles, Cycle, NewCycle, Opened, WipeSource},
        },
        equipes::service as equipes,
        panneaux::{self, Panneau, Salons},
        permissions::Perm,
    },
    util::time::{DbTime, days, format_date_label},
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use twilight_model::id::{Id, marker::GuildMarker};
use utoipa::{IntoParams, ToSchema};

/// Cycles archivés par page.
const PAGE_SIZE: i64 = 20;

/// D'où vient l'heure du wipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum WipeSourceKey {
    /// Ouverture saisie + 7 jours.
    Calcul,
    /// Estimation de ROB RUN Status.
    Estimation,
    /// Saisie à la main.
    Manuel,
}

impl From<WipeSource> for WipeSourceKey {
    fn from(source: WipeSource) -> Self {
        match source {
            WipeSource::Computed => Self::Calcul,
            WipeSource::Estimate => Self::Estimation,
            WipeSource::Manual => Self::Manuel,
        }
    }
}

/// Cycle du clan sur un serveur de jeu. Dates en ISO 8601 UTC.
#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CycleSummary {
    pub id: String,
    /// Identifiant du serveur de jeu, forme canonique (`EU-0 1810`).
    pub server_id: String,
    /// Nom du serveur de jeu en deux mots.
    #[schema(required = true)]
    pub server_name: Option<String>,
    pub opened_at: String,
    pub wipe_at: String,
    pub wipe_source: WipeSourceKey,
    /// `null` : cycle en cours.
    #[schema(required = true)]
    pub closed_at: Option<String>,
    /// Jour du cycle (1 à 7) ; `null` avant l'ouverture, après le wipe ou une fois clos.
    #[schema(required = true, minimum = 1, maximum = 7)]
    pub day: Option<u8>,
    /// Secondes avant le wipe (compte à rebours) ; `null` une fois le wipe passé ou le cycle clos.
    #[schema(required = true)]
    pub seconds_left: Option<i64>,
}

pub fn summary(cycle: &Cycle, now: DbTime) -> CycleSummary {
    let running = cycle.closed_at.is_none();
    CycleSummary {
        id: cycle.id.clone(),
        server_id: cycle.server_id.clone(),
        server_name: cycle.server_name.clone(),
        opened_at: iso_db(cycle.opened_at),
        wipe_at: iso_db(cycle.wipe_at),
        wipe_source: cycle.source().into(),
        closed_at: cycle.closed_at.map(iso_db),
        day: if running { cycle::day_of(cycle.opened_at, cycle.wipe_at, now) } else { None },
        seconds_left: (running && cycle.wipe_at > now).then(|| (cycle.wipe_at.0 - now.0).as_secs()),
    }
}

/// Cycle de l'adresse, sur ce serveur Discord ; inconnu : 404.
pub async fn find(ctx: &Ctx, guild_id: Id<GuildMarker>, id: &str) -> ApiResult<Cycle> {
    donnees::cycle(&ctx.db, &guild_id.to_string(), id.trim())
        .await?
        .ok_or_else(|| ApiError::not_found("Cycle introuvable."))
}

/// Objectif d'un jour du cycle.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    #[schema(minimum = 1, maximum = 7)]
    pub day: u8,
    pub text: String,
}

/// Serveur de jeu proposé pour le prochain cycle.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub id: String,
    pub server_id: String,
    #[schema(required = true)]
    pub server_name: Option<String>,
    pub votes: i64,
    /// La personne connectée a voté pour elle.
    pub mine: bool,
}

/// Vote du prochain serveur de jeu, la proposition la plus votée d'abord.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Vote {
    pub proposals: Vec<Proposal>,
}

async fn goals(ctx: &Ctx, guild: &str) -> anyhow::Result<Vec<Goal>> {
    Ok(cycles::goals(&ctx.db, guild).await?.into_iter().map(|(day, text)| Goal { day, text }).collect())
}

async fn vote(ctx: &Ctx, guild: &str, user: &str) -> anyhow::Result<Vote> {
    let mine = donnees::vote_of(&ctx.db, guild, user).await?;
    let proposals = cycles::tally(&ctx.db, guild)
        .await?
        .into_iter()
        .map(|t| Proposal {
            mine: mine.as_deref() == Some(t.id.as_str()),
            id: t.id,
            server_id: t.server_id,
            server_name: t.server_name,
            votes: t.votes,
        })
        .collect();
    Ok(Vote { proposals })
}

// ---------------------------------------------------------------------------
// Lecture

/// Page de l'archive des cycles.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CycleSummaryPage {
    pub items: Vec<CycleSummary>,
    pub total: i64,
    /// 1 = première page.
    pub page: i64,
    pub page_size: i64,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CyclesResponse {
    /// Heure du serveur (ISO 8601 UTC), pour caler les comptes à rebours.
    pub now: String,
    /// Cycles en cours, le prochain wipe d'abord.
    pub active: Vec<CycleSummary>,
    /// Cycles clos, le plus récent d'abord.
    #[schema(value_type = CycleSummaryPage)]
    pub archive: Page<CycleSummary>,
    /// Objectifs des jours 1 à 7 (jours sans objectif absents).
    pub goals: Vec<Goal>,
    pub vote: Vote,
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CyclesQuery {
    /// Page de l'archive (1 = première).
    page: Option<String>,
}

/// Cycles en cours, archive paginée, objectifs du jour et vote (membres du clan).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/cycles", tag = "cycles", operation_id = "getCycles",
    params(("guild" = String, Path, description = "Identifiant du serveur"), CyclesQuery),
    responses(
        (status = 200, description = "Cycles", body = CyclesResponse),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn list(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    ApiQuery(query): ApiQuery<CyclesQuery>,
) -> ApiResult {
    let guild_id = require_clan(&session, &guild)?;
    let gid = guild_id.to_string();
    let now = DbTime::now();
    let (_, total) = donnees::archive_page(&ctx.db, &gid, 0, 0).await?;
    let (page, offset) = clamp_page(page_number(query.page.as_deref()), total, PAGE_SIZE);
    let (archived, total) = donnees::archive_page(&ctx.db, &gid, PAGE_SIZE, offset).await?;
    Ok(json(&CyclesResponse {
        now: iso_db(now),
        active: cycles::active(&ctx.db, &gid).await?.iter().map(|c| summary(c, now)).collect(),
        archive: Page { items: archived.iter().map(|c| summary(c, now)).collect(), total, page, page_size: PAGE_SIZE },
        goals: goals(&ctx, &gid).await?,
        vote: vote(&ctx, &gid, &session.viewer.id.to_string()).await?,
    }))
}

/// Temps de jeu d'un membre sur le cycle.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MemberPlaytime {
    pub member: MemberRef,
    pub seconds: i64,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CycleDetail {
    pub now: String,
    pub cycle: CycleSummary,
    pub goals: Vec<Goal>,
    pub teams: Vec<TeamView>,
    /// Temps de jeu par membre sur le cycle, le plus long d'abord (comptes
    /// masqués exclus, sauf le sien et pour le staff).
    pub playtime: Vec<MemberPlaytime>,
}

/// Détail d'un cycle : jour, objectifs, équipes, temps de jeu par membre (membres du clan).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/cycles/{cycle}", tag = "cycles", operation_id = "getCycle",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("cycle" = String, Path, description = "Identifiant du cycle"),
    ),
    responses(
        (status = 200, description = "Cycle", body = CycleDetail),
        (status = 403, description = "Hors du clan", body = super::ErrorBody),
        (status = 404, description = "Cycle introuvable", body = super::ErrorBody),
    )
)]
pub async fn show(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, id)): Path<(String, String)>,
) -> ApiResult {
    let guild_id = require_clan(&session, &guild)?;
    let gid = guild_id.to_string();
    let cycle = find(&ctx, guild_id, &id).await?;
    let now = DbTime::now();
    let sight = Sight::of(&session, guild_id);
    let lookup = Lookup::load(&ctx, &session, guild_id, sight.clone()).await?;
    let teams = equipes::board(&ctx.db, &gid, &cycle.id).await?.into_iter().map(|t| lookup.team(t)).collect();

    let end = DbTime(cycle.closed_at.unwrap_or(cycle.wipe_at).0.min(now.0));
    let totals = donnees::playtime_by_member(&ctx.db, &gid, cycle.opened_at, end).await?;
    let roster = membres::roster(&ctx, &gid).await?;
    let members = Members::new(&ctx, guild_id);
    let mut playtime: Vec<MemberPlaytime> = totals
        .into_iter()
        .filter(|(user, _)| roster.get(user).is_some_and(|p| sight.sees(&p.link)))
        .map(|(user, seconds)| MemberPlaytime { member: members.get(&user), seconds })
        .collect();
    playtime.sort_by(|a, b| b.seconds.cmp(&a.seconds).then_with(|| a.member.name.cmp(&b.member.name)));

    Ok(json(&CycleDetail {
        now: iso_db(now),
        cycle: summary(&cycle, now),
        goals: goals(&ctx, &gid).await?,
        teams,
        playtime,
    }))
}

// ---------------------------------------------------------------------------
// Écritures

/// Instant ISO 8601 saisi (`2026-12-01T17:00:00Z`, ou avec décalage).
fn parse_instant(raw: &str, field: &str) -> ApiResult<DbTime> {
    raw.trim()
        .parse::<jiff::Timestamp>()
        .ok()
        .filter(|instant| crate::util::time::plausible_instant(*instant))
        .map(DbTime)
        .ok_or_else(|| ApiError::invalid(format!("{field} illisible : date ISO 8601 attendue (2026-12-01T17:00:00Z).")))
}

fn server_id(raw: &str) -> ApiResult<String> {
    cycle::normalize_server_id(raw)
        .ok_or_else(|| ApiError::invalid("Identifiant de serveur de jeu illisible : il ressemble à « EU-0 1810 »."))
}

/// Nom facultatif du serveur de jeu : même limite que la commande Discord et le formulaire.
fn server_name(raw: Option<&str>) -> ApiResult<Option<&str>> {
    let name = raw.map(str::trim).filter(|name| !name.is_empty());
    if name.is_some_and(|name| name.chars().count() > NAME_MAX) {
        return Err(ApiError::invalid(format!("Le nom du serveur de jeu tient en {NAME_MAX} caractères.")));
    }
    Ok(name)
}

/// Serveur de jeu à déclarer pour un nouveau cycle. Au moins une heure est
/// requise : l'ouverture (wipe = ouverture + 7 jours) ou le wipe.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CycleOpen {
    /// Identifiant du serveur de jeu, saisi librement (`eu-01810`, `EU-0 1810`…).
    pub server_id: String,
    pub server_name: Option<String>,
    /// Ouverture du serveur de jeu (ISO 8601). Une ouverture ancienne est
    /// avancée à la semaine en cours.
    pub opened_at: Option<String>,
    /// Wipe saisi à la main (ISO 8601) ; prime sur le calcul.
    pub wipe_at: Option<String>,
}

/// Ouverture et wipe du cycle à partir de la saisie.
fn timing(open: &CycleOpen, now: DbTime) -> ApiResult<(DbTime, DbTime, WipeSource)> {
    let opened = open.opened_at.as_deref().map(|raw| parse_instant(raw, "Ouverture")).transpose()?;
    let wipe = open.wipe_at.as_deref().map(|raw| parse_instant(raw, "Wipe")).transpose()?;
    match (opened, wipe) {
        (None, None) => Err(ApiError::invalid(
            "Saisis l'ouverture ou le wipe du serveur de jeu : l'estimation de ROB RUN Status n'est proposée que sur Discord.",
        )),
        (Some(opened), None) => {
            let (opened, wipe) = cycle::running_week(opened, now);
            Ok((opened, wipe, WipeSource::Computed))
        }
        (None, Some(wipe)) => Ok((DbTime(wipe.0 - days(CYCLE_DAYS)), wipe, WipeSource::Manual)),
        (Some(opened), Some(wipe)) if wipe > opened => Ok((opened, wipe, WipeSource::Manual)),
        (Some(_), Some(_)) => Err(ApiError::invalid("Le wipe doit suivre l'ouverture du serveur de jeu.")),
    }
}

/// Déclare le serveur de jeu d'un nouveau cycle (`cycle.gerer`, journal).
#[utoipa::path(
    post, path = "/api/guilds/{guild}/cycles", tag = "cycles", operation_id = "openCycle",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = CycleOpen,
    responses(
        (status = 201, description = "Cycle ouvert", body = CycleSummary),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 409, description = "Cycle déjà en cours sur ce serveur de jeu", body = super::ErrorBody),
        (status = 422, description = "Saisie refusée (identifiant, heures)", body = super::ErrorBody),
    )
)]
pub async fn open(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(body): JsonBody<CycleOpen>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::CycleGerer)?;
    let server = server_id(&body.server_id)?;
    let now = DbTime::now();
    let (opened_at, wipe_at, source) = timing(&body, now)?;
    let (gid, by) = (guild_id.to_string(), session.viewer.id.to_string());
    let new = NewCycle {
        guild: &gid,
        server_id: &server,
        server_name: server_name(body.server_name.as_deref())?,
        opened_at,
        wipe_at,
        source,
        by: &by,
    };
    let cycle = match cycles::open(&ctx.db, new, now).await? {
        Opened::New(cycle) => cycle,
        Opened::Already(_) => {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                format!("Le clan a déjà un cycle en cours sur {server} : clos-le d'abord."),
            ));
        }
    };
    let details = format!("**{server}** — wipe le {}", format_date_label(cycle.wipe_at));
    record(&ctx, &session, guild_id, Entry::new(Action::CycleOpen, None, details)).await;
    panneaux::after_site_write(&ctx, guild_id.to_string(), Salons::Aucun);
    crate::modules::stats::panel::request(&guild_id.to_string());
    Ok(created(&summary(&cycle, now)))
}

/// Wipe corrigé à la main.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WipeUpdate {
    /// Nouveau wipe (ISO 8601), après l'ouverture.
    pub wipe_at: String,
}

/// Corrige le wipe d'un cycle en cours (`cycle.gerer`, journal).
#[utoipa::path(
    put, path = "/api/guilds/{guild}/cycles/{cycle}/wipe", tag = "cycles", operation_id = "setCycleWipe",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("cycle" = String, Path, description = "Identifiant du cycle"),
    ),
    request_body = WipeUpdate,
    responses(
        (status = 200, description = "Cycle à jour", body = CycleSummary),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Cycle introuvable", body = super::ErrorBody),
        (status = 409, description = "Cycle clos", body = super::ErrorBody),
        (status = 422, description = "Wipe illisible ou avant l'ouverture", body = super::ErrorBody),
    )
)]
pub async fn set_wipe(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, id)): Path<(String, String)>,
    JsonBody(body): JsonBody<WipeUpdate>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::CycleGerer)?;
    let cycle = find(&ctx, guild_id, &id).await?;
    if cycle.closed_at.is_some() {
        return Err(ApiError::new(StatusCode::CONFLICT, "Ce cycle est clos : son wipe ne change plus."));
    }
    let wipe = parse_instant(&body.wipe_at, "Wipe")?;
    let now = DbTime::now();
    let gid = guild_id.to_string();
    if !cycles::set_wipe(&ctx.db, &gid, &cycle.id, wipe, WipeSource::Manual, now).await? {
        return Err(ApiError::invalid("Le wipe doit suivre l'ouverture du serveur de jeu."));
    }
    let details = format!("**{}** — wipe corrigé : {}", cycle.server_id, format_date_label(wipe));
    record(&ctx, &session, guild_id, Entry::new(Action::CycleUpdate, None, details)).await;
    panneaux::refresh_in_background(&ctx, guild_id.to_string(), Panneau::Cycle);
    Ok(json(&summary(&find(&ctx, guild_id, &cycle.id).await?, now)))
}

/// Clôt un cycle en cours (`cycle.gerer`, journal) : il passe à l'archive.
#[utoipa::path(
    post, path = "/api/guilds/{guild}/cycles/{cycle}/cloture", tag = "cycles", operation_id = "closeCycle",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("cycle" = String, Path, description = "Identifiant du cycle"),
    ),
    responses(
        (status = 200, description = "Cycle clos", body = CycleSummary),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Cycle introuvable", body = super::ErrorBody),
        (status = 409, description = "Déjà clos", body = super::ErrorBody),
    )
)]
pub async fn close(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, id)): Path<(String, String)>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::CycleGerer)?;
    let cycle = find(&ctx, guild_id, &id).await?;
    let now = DbTime::now();
    // Comme /cycle clore sur Discord : bilan publié et objectifs archivés.
    if !cycle::cron::close_now(&ctx, &guild_id.to_string(), &cycle, now, true).await? {
        return Err(ApiError::new(StatusCode::CONFLICT, "Ce cycle est déjà clos."));
    }
    let details = format!("**{}** (avec bilan)", cycle.server_id);
    record(&ctx, &session, guild_id, Entry::new(Action::CycleClose, None, details)).await;
    panneaux::after_site_write(&ctx, guild_id.to_string(), Salons::Aucun);
    crate::modules::stats::panel::request(&guild_id.to_string());
    Ok(json(&summary(&find(&ctx, guild_id, &cycle.id).await?, now)))
}

/// Objectif d'un jour ; vide : le retirer.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GoalUpdate {
    pub text: String,
}

/// Fixe l'objectif d'un jour du cycle, 1 à 7 (`cycle.objectifs`).
#[utoipa::path(
    put, path = "/api/guilds/{guild}/objectifs/{day}", tag = "cycles", operation_id = "setCycleGoal",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("day" = u8, Path, description = "Jour du cycle, 1 à 7"),
    ),
    request_body = GoalUpdate,
    responses(
        (status = 200, description = "Objectifs à jour", body = [Goal]),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 422, description = "Jour hors du cycle ou texte trop long", body = super::ErrorBody),
    )
)]
pub async fn set_goal(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, day)): Path<(String, String)>,
    JsonBody(body): JsonBody<GoalUpdate>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::CycleObjectifs)?;
    let gid = guild_id.to_string();
    if body.text.trim().chars().count() > GOAL_MAX {
        return Err(ApiError::invalid(format!("Objectif trop long ({GOAL_MAX} caractères au plus).")));
    }
    let out_of_cycle = || ApiError::invalid("Jour hors du cycle : de 1 à 7.");
    let day = day.trim().parse::<u8>().map_err(|_| out_of_cycle())?;
    if !cycles::set_goal(&ctx.db, &gid, day, &body.text).await? {
        return Err(out_of_cycle());
    }
    // Même trace que /cycle objectif sur Discord.
    let text = body.text.trim();
    let summary = if text.is_empty() { format!("J{day} retiré") } else { format!("J{day} : {text}") };
    record(&ctx, &session, guild_id, Entry::new(Action::CycleUpdate, None, format!("Objectif {summary}"))).await;
    panneaux::refresh_in_background(&ctx, guild_id.to_string(), Panneau::Cycle);
    Ok(json(&goals(&ctx, &gid).await?))
}

/// Serveur de jeu proposé pour le prochain cycle.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProposalCreate {
    pub server_id: String,
    pub server_name: Option<String>,
}

/// Propose un serveur de jeu pour le prochain cycle (`cycle.voter`).
#[utoipa::path(
    post, path = "/api/guilds/{guild}/propositions", tag = "cycles", operation_id = "proposeServer",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = ProposalCreate,
    responses(
        (status = 200, description = "Vote à jour", body = Vote),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 422, description = "Identifiant illisible, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn propose(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(body): JsonBody<ProposalCreate>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::CycleVoter)?;
    require_rank(&session, guild_id)?;
    let server = server_id(&body.server_id)?;
    let name = server_name(body.server_name.as_deref())?;
    let (gid, me) = (guild_id.to_string(), session.viewer.id.to_string());
    cycles::propose(&ctx.db, &gid, &server, name, &me, DbTime::now()).await?;
    panneaux::refresh_in_background(&ctx, guild_id.to_string(), Panneau::Cycle);
    Ok(json(&vote(&ctx, &gid, &me).await?))
}

/// Donne sa voix à une proposition (`cycle.voter`) ; elle quitte la précédente.
#[utoipa::path(
    put, path = "/api/guilds/{guild}/propositions/{proposal}/vote", tag = "cycles", operation_id = "voteServer",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("proposal" = String, Path, description = "Identifiant de la proposition"),
    ),
    responses(
        (status = 200, description = "Vote à jour", body = Vote),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Proposition introuvable", body = super::ErrorBody),
    )
)]
pub async fn cast_vote(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, proposal)): Path<(String, String)>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::CycleVoter)?;
    require_rank(&session, guild_id)?;
    let (gid, me) = (guild_id.to_string(), session.viewer.id.to_string());
    if !cycles::vote(&ctx.db, &gid, &me, proposal.trim()).await? {
        return Err(ApiError::not_found("Proposition introuvable."));
    }
    panneaux::refresh_in_background(&ctx, guild_id.to_string(), Panneau::Cycle);
    Ok(json(&vote(&ctx, &gid, &me).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(day: i8, hour: i8) -> DbTime {
        crate::util::time::utc(2026, 12, day, hour, 0, 0)
    }

    fn input(opened: Option<&str>, wipe: Option<&str>) -> CycleOpen {
        CycleOpen {
            server_id: "EU-0 1810".into(),
            server_name: None,
            opened_at: opened.map(str::to_owned),
            wipe_at: wipe.map(str::to_owned),
        }
    }

    #[test]
    fn opening_needs_an_hour_typed_in() {
        let now = at(3, 9);
        let refused = timing(&input(None, None), now).unwrap_err();
        assert!(refused.message().contains("Discord"));
        // Ouverture seule : wipe calculé, ouverture ancienne avancée à la semaine en cours.
        assert_eq!(
            timing(&input(Some("2026-12-01T17:00:00Z"), None), now).unwrap(),
            (at(1, 17), at(8, 17), WipeSource::Computed)
        );
        assert_eq!(
            timing(&input(Some("2026-11-24T18:00:00+01:00"), None), now).unwrap(),
            (at(1, 17), at(8, 17), WipeSource::Computed)
        );
        // Wipe seul, ou les deux : saisie à la main.
        assert_eq!(
            timing(&input(None, Some("2026-12-08T17:00:00Z")), now).unwrap(),
            (at(1, 17), at(8, 17), WipeSource::Manual)
        );
        assert_eq!(
            timing(&input(Some("2026-12-01T17:00:00Z"), Some("2026-12-09T17:00:00Z")), now).unwrap().1,
            at(9, 17)
        );
        assert!(timing(&input(Some("2026-12-09T17:00:00Z"), Some("2026-12-08T17:00:00Z")), now).is_err());
        assert!(timing(&input(Some("demain"), None), now).unwrap_err().message().contains("ISO 8601"));
    }
}
