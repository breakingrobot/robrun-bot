//! Classements : temps de jeu, assiduité, défenses, temps de réponse,
//! années de prison par cycle ou de tous les temps, temps total relevé sur
//! Steam (quelle que soit la période, sans distinction), distinctions du cycle,
//! résultats du clan ; déclaration des années de prison.
//!
//! Mêmes calculs que `/stats` (`modules::stats`) : seuls les membres actuels du
//! clan apparaissent. Une déclaration est journalisée et recharge la page en
//! direct, comme depuis Discord.

use super::{ApiError, ApiQuery, ApiResult, JsonBody, MemberRef, Members, Session, clan::record, iso_db, json};
use crate::{
    context::{Context, Ctx},
    modules::{
        audit::{Action, Entry},
        permissions::{Perm, service as permissions},
        stats::{
            self, Category, MIN_DEFENSES_FOR_SPEED, default_cycle, may_declare,
            service::{self, Period, Submission},
        },
    },
    util::time::DbTime,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use twilight_model::id::{Id, marker::GuildMarker};
use utoipa::{IntoParams, ToSchema};

/// Cycles proposés au choix de la période.
const CYCLES_LISTED: i64 = 30;
/// Valeur du paramètre `cycle` pour tous les temps.
const ALL_TIME: &str = "tout";

/// Catégorie de classement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StatsCategory {
    TempsDeJeu,
    Assiduite,
    Defenses,
    Reactivite,
    Prison,
    TempsSteam,
}

impl From<Category> for StatsCategory {
    fn from(category: Category) -> Self {
        match category {
            Category::TempsDeJeu => Self::TempsDeJeu,
            Category::Assiduite => Self::Assiduite,
            Category::Defenses => Self::Defenses,
            Category::Reactivite => Self::Reactivite,
            Category::Prison => Self::Prison,
            Category::TempsSteam => Self::TempsSteam,
        }
    }
}

/// Cycle au choix de la période.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StatsCycle {
    pub id: String,
    /// « Cycle EU-0 1810 · Burning Peak ».
    pub label: String,
    pub opened_at: String,
    pub active: bool,
}

/// Ligne d'un classement.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StatsLine {
    /// Rang, partagé par les ex æquo (1, 1, 3).
    pub rank: i64,
    pub member: MemberRef,
    /// Secondes (temps de jeu, temps de réponse, temps total Steam), ops, défenses ou années.
    pub value: i64,
    /// Valeur lisible : « 12 h 05 min », « 4 ops », « 45 s ».
    pub display: String,
}

/// Classement d'une catégorie.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StatsBoardView {
    pub category: StatsCategory,
    pub label: String,
    /// Le plus petit est le meilleur (temps de réponse).
    pub lower_is_better: bool,
    pub lines: Vec<StatsLine>,
}

/// Distinction du cycle : les premiers d'une catégorie.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StatsAward {
    pub category: StatsCategory,
    /// « Rempart », « Éclair »…
    pub title: String,
    pub members: Vec<MemberRef>,
    pub display: String,
}

/// Résultats du clan sur la période.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StatsCollective {
    pub ops_won: i64,
    pub ops_lost: i64,
    pub alerts_repelled: i64,
    pub alerts_raided: i64,
    pub false_alarms: i64,
}

/// Déclaration de la personne connectée pour le cycle montré.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StatsJail {
    pub cycle_id: String,
    /// Années déclarées ; `null` : rien.
    #[schema(required = true)]
    pub years: Option<i64>,
    /// Encore déclarable (cycle en cours ou clos depuis moins de 48 h).
    pub open: bool,
}

/// Classements d'une période.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StatsResponse {
    /// Cycle montré ; `null` : tous les temps.
    #[schema(required = true)]
    pub cycle_id: Option<String>,
    pub label: String,
    /// Début de la période ; `null` : depuis toujours.
    #[schema(required = true)]
    pub from: Option<String>,
    pub to: String,
    /// Cycles au choix : en cours, puis les derniers clos.
    pub cycles: Vec<StatsCycle>,
    pub boards: Vec<StatsBoardView>,
    /// Distinctions du cycle (provisoires tant qu'il est en cours) ; vide pour tous les temps.
    pub awards: Vec<StatsAward>,
    /// Le cycle est clos : ses distinctions sont définitives.
    pub awards_final: bool,
    pub collective: StatsCollective,
    /// Déclaration de prison pour le cycle montré ; `null` pour tous les temps.
    #[schema(required = true)]
    pub jail: Option<StatsJail>,
    /// `stats.declarer` et membre du clan.
    pub can_declare: bool,
    /// `stats.gerer` : corriger la déclaration d'un membre, hors délai.
    pub can_manage: bool,
    /// Membres actuels du clan, par nom, pour la correction par le staff ; vide sans `stats.gerer`.
    pub clan_members: Vec<MemberRef>,
    /// Défenses qu'il faut pour entrer au classement du temps de réponse.
    pub min_defenses_for_speed: i64,
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct StatsQuery {
    /// Identifiant du cycle, ou `tout` pour tous les temps (défaut : cycle en cours, sinon le dernier clos).
    cycle: Option<String>,
}

async fn in_clan(ctx: &Ctx, guild_id: Id<GuildMarker>, user: Id<twilight_model::id::marker::UserMarker>) -> bool {
    crate::modules::permissions::in_group(ctx, guild_id, user).await.unwrap_or(false)
}

/// Classements d'un cycle ou de tous les temps (`stats.voir`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/stats", tag = "stats", operation_id = "getStats",
    params(("guild" = String, Path, description = "Identifiant du serveur"), StatsQuery),
    responses(
        (status = 200, description = "Classements", body = StatsResponse),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Cycle inconnu sur ce serveur", body = super::ErrorBody),
    )
)]
pub async fn show(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    ApiQuery(query): ApiQuery<StatsQuery>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::StatsVoir)?;
    let (gid, now) = (guild_id.to_string(), DbTime::now());
    let cycles = service::cycles(&ctx.db, &gid, CYCLES_LISTED).await?;
    let cycle = match query.cycle.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
        Some(ALL_TIME) => None,
        Some(id) => match cycles.iter().find(|c| c.id == id) {
            Some(cycle) => Some(cycle.clone()),
            None => {
                Some(service::cycle(&ctx.db, &gid, id).await?.ok_or_else(|| ApiError::not_found(service::NO_CYCLE))?)
            }
        },
        None => default_cycle(&cycles).cloned(),
    };
    let period = cycle.as_ref().map_or_else(|| Period::all_time(now), |cycle| Period::cycle(cycle, now));
    let figures = service::figures(&ctx.db, &gid, &period).await?;
    let roles = permissions::roles(&ctx.db, &gid).await?;
    let clan = service::clan(&ctx, guild_id, &roles);
    let members = Members::new(&ctx, guild_id);
    let boards = Category::ALL
        .into_iter()
        .map(|category| StatsBoardView {
            category: category.into(),
            label: category.label().to_owned(),
            lower_is_better: category.lower_is_better(),
            lines: stats::rank(&figures, &clan, category)
                .into_iter()
                .map(|line| StatsLine {
                    rank: line.rank as i64,
                    member: members.get(&line.user),
                    value: line.value,
                    display: category.display(line.value),
                })
                .collect(),
        })
        .collect();
    let awards = match &cycle {
        Some(_) => stats::awards(&figures, &clan)
            .into_iter()
            .map(|award| StatsAward {
                category: award.category.into(),
                title: award.category.award().unwrap_or_default().to_owned(),
                members: award.users.iter().map(|user| members.get(user)).collect(),
                display: award.category.display(award.value),
            })
            .collect(),
        None => Vec::new(),
    };
    let results = service::collective(&ctx.db, &gid, &period).await?;
    let me = session.viewer.id.to_string();
    let jail = match &cycle {
        Some(cycle) => Some(StatsJail {
            cycle_id: cycle.id.clone(),
            years: service::declared(&ctx.db, &gid, &cycle.id, &me).await?,
            open: may_declare(cycle, false, now).is_ok(),
        }),
        None => None,
    };
    let can_declare = session.can(guild_id, Perm::StatsDeclarer) && in_clan(&ctx, guild_id, session.viewer.id).await;
    let can_manage = session.can(guild_id, Perm::StatsGerer);
    let mut clan_members: Vec<MemberRef> =
        if can_manage { clan.iter().map(|user| members.get(user)).collect() } else { Vec::new() };
    clan_members.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.id.cmp(&b.id)));
    Ok(json(&StatsResponse {
        cycle_id: cycle.as_ref().map(|c| c.id.clone()),
        label: service::period_label(cycle.as_ref()),
        from: cycle.as_ref().map(|_| iso_db(period.from)),
        to: iso_db(period.to),
        cycles: cycles
            .iter()
            .map(|c| StatsCycle {
                id: c.id.clone(),
                label: service::period_label(Some(c)),
                opened_at: iso_db(c.opened_at),
                active: c.closed_at.is_none(),
            })
            .collect(),
        boards,
        awards,
        awards_final: cycle.as_ref().is_some_and(|c| c.closed_at.is_some()),
        collective: StatsCollective {
            ops_won: results.ops_won,
            ops_lost: results.ops_lost,
            alerts_repelled: results.alerts_repelled,
            alerts_raided: results.alerts_raided,
            false_alarms: results.false_alarms,
        },
        jail,
        can_declare,
        can_manage,
        clan_members,
        min_defenses_for_speed: MIN_DEFENSES_FOR_SPEED as i64,
    }))
}

/// Déclaration d'années de prison.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct JailDeclare {
    pub cycle_id: String,
    /// 0 à 40 ; 0 efface la déclaration.
    pub years: i64,
    /// Staff (`stats.gerer`) : membre dont on corrige la déclaration ; absent : soi.
    pub user_id: Option<String>,
}

/// Déclaration enregistrée.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct JailDeclared {
    pub cycle_id: String,
    pub user_id: String,
    pub years: i64,
}

/// Déclare ses années de prison d'un cycle (`stats.declarer`), ou corrige
/// celles d'un membre (`stats.gerer`).
#[utoipa::path(
    put, path = "/api/guilds/{guild}/stats/prison", tag = "stats", operation_id = "declareJailYears",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = JailDeclare,
    responses(
        (status = 200, description = "Déclaration enregistrée", body = JailDeclared),
        (status = 403, description = "Droit insuffisant (pour un autre : `stats.gerer`)", body = super::ErrorBody),
        (status = 404, description = "Cycle inconnu sur ce serveur", body = super::ErrorBody),
        (status = 409, description = "Cycle clos depuis plus de 48 h", body = super::ErrorBody),
        (status = 422, description = "Années hors bornes, ou membre hors du clan", body = super::ErrorBody),
    )
)]
pub async fn declare(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(body): JsonBody<JailDeclare>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::StatsDeclarer)?;
    let target = match body.user_id.as_deref().map(str::trim).filter(|u| !u.is_empty()) {
        Some(raw) => super::parse_user(raw)?,
        None => session.viewer.id,
    };
    if target != session.viewer.id && !session.can(guild_id, Perm::StatsGerer) {
        return Err(session.denied(guild_id, Perm::StatsGerer));
    }
    super::require_member(&ctx, guild_id, target).await?;
    let (gid, user, me) = (guild_id.to_string(), target.to_string(), session.viewer.id.to_string());
    let manager = session.can(guild_id, Perm::StatsGerer);
    let ask =
        Submission { guild: &gid, cycle_id: body.cycle_id.trim(), user: &user, years: body.years, by: &me, manager };
    let done = service::submit(&ctx.db, ask, DbTime::now()).await?.map_err(|message| {
        if message == service::NO_CYCLE {
            ApiError::not_found(message)
        } else if stats::parse_years(body.years).is_err() {
            ApiError::invalid(message)
        } else {
            ApiError::new(StatusCode::CONFLICT, message)
        }
    })?;
    let line = service::journal_line(&user, &done);
    record(&ctx, &session, guild_id, Entry::new(Action::StatsPrison, Some(user.clone()), line)).await;
    service::changed(&ctx, &gid);
    Ok(json(&JailDeclared { cycle_id: done.cycle.id, user_id: user, years: done.years }))
}
