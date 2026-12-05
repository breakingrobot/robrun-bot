//! Minuteurs de production : tableau (mes minuteurs, ceux du clan, durées
//! calculées pour moi, améliorations, durées de référence), lancer, arrêter,
//! relancer, améliorations, réglage d'une durée de référence.
//!
//! Mêmes parcours que `/minuteur` (`modules::minuteurs::actions`) : le
//! tableau Discord et le direct suivent pareil ; seul le changement d'une durée
//! de référence est journalisé.

use super::{
    ApiError, ApiResult, JsonBody, MemberRef, Members, Session, clan::record, created, iso_db, json, no_content,
    require_member,
};
use crate::{
    context::Context,
    modules::{
        audit::{Action, Entry},
        minuteurs::{
            Kind, MAX_ACTIVE, Setting, Unit, Upgrades, actions, duration,
            service::{self, Timer},
            too_many, views,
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

/// Ce qu'on minute.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TimerKind {
    Culture,
    Labo,
    Congelateur,
    Cargo,
    Coffre,
    Blanchiment,
}

impl From<Kind> for TimerKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Culture => Self::Culture,
            Kind::Labo => Self::Labo,
            Kind::Congelateur => Self::Congelateur,
            Kind::Cargo => Self::Cargo,
            Kind::Coffre => Self::Coffre,
            Kind::Blanchiment => Self::Blanchiment,
        }
    }
}

impl From<TimerKind> for Kind {
    fn from(kind: TimerKind) -> Self {
        match kind {
            TimerKind::Culture => Self::Culture,
            TimerKind::Labo => Self::Labo,
            TimerKind::Congelateur => Self::Congelateur,
            TimerKind::Cargo => Self::Cargo,
            TimerKind::Coffre => Self::Coffre,
            TimerKind::Blanchiment => Self::Blanchiment,
        }
    }
}

/// Un minuteur, en cours ou terminé.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TimerView {
    pub id: String,
    pub kind: TimerKind,
    pub name: String,
    pub owner: MemberRef,
    /// Durée totale.
    pub seconds: i64,
    /// Durée saisie à la main (« Relancer » la garde).
    pub custom: bool,
    pub started_at: String,
    pub due_at: String,
    /// Message privé d'échéance envoyé : terminé.
    #[schema(required = true)]
    pub finished_at: Option<String>,
    /// Minuteur de la personne connectée.
    pub mine: bool,
}

/// Durée d'un type pour la personne connectée (ses améliorations, les réglages du serveur).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TimerKindChoice {
    pub kind: TimerKind,
    pub label: String,
    pub seconds: i64,
}

/// Améliorations mémorisées.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TimerUpgrades {
    pub fan: bool,
    pub pump: bool,
    pub uv_lamp: bool,
    /// Réacteur du labo, 1 à 3.
    pub reactor: i64,
    /// Outils d'ouverture, 0 à 3.
    pub tools: i64,
}

impl From<Upgrades> for TimerUpgrades {
    fn from(u: Upgrades) -> Self {
        Self { fan: u.fan, pump: u.pump, uv_lamp: u.uv_lamp, reactor: u.reactor, tools: u.tools }
    }
}

impl From<TimerUpgrades> for Upgrades {
    fn from(u: TimerUpgrades) -> Self {
        Self { fan: u.fan, pump: u.pump, uv_lamp: u.uv_lamp, reactor: u.reactor, tools: u.tools }
    }
}

/// Unité d'un réglage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TimerSettingUnit {
    Minutes,
    Percent,
}

/// Durée de référence (ou gain d'amélioration) du serveur.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TimerSettingView {
    pub key: String,
    pub label: String,
    pub unit: TimerSettingUnit,
    pub value: i64,
    pub default_value: i64,
    pub min: i64,
    pub max: i64,
}

fn setting_view(setting: Setting, value: i64) -> TimerSettingView {
    let (min, max) = setting.bounds();
    TimerSettingView {
        key: setting.key().to_owned(),
        label: setting.label().to_owned(),
        unit: match setting.unit() {
            Unit::Minutes => TimerSettingUnit::Minutes,
            Unit::Percent => TimerSettingUnit::Percent,
        },
        value,
        default_value: setting.default_value(),
        min,
        max,
    }
}

/// Tableau des minuteurs.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TimerBoard {
    /// Minuteurs de la personne : en cours, puis terminés (gardés deux jours).
    pub mine: Vec<TimerView>,
    /// Minuteurs en cours de tout le clan, le plus proche d'abord.
    pub clan: Vec<TimerView>,
    pub kinds: Vec<TimerKindChoice>,
    pub upgrades: TimerUpgrades,
    pub settings: Vec<TimerSettingView>,
    /// `minuteur.regler` : changer les durées de référence.
    pub can_manage: bool,
    /// Minuteurs en cours par personne, au plus.
    pub max_active: i64,
}

fn view(members: &Members<'_>, me: &str, timer: &Timer) -> TimerView {
    TimerView {
        id: timer.id.clone(),
        kind: timer.kind().into(),
        name: timer.name.clone(),
        owner: members.get(&timer.user_id),
        seconds: timer.seconds,
        custom: timer.custom,
        started_at: iso_db(timer.started_at),
        due_at: iso_db(timer.due_at),
        finished_at: timer.notified_at.map(iso_db),
        mine: timer.user_id == me,
    }
}

fn one(ctx: &Context, session: &Session, guild_id: Id<GuildMarker>, timer: &Timer) -> TimerView {
    view(&Members::new(ctx, guild_id), &session.viewer.id.to_string(), timer)
}

/// Mes minuteurs, ceux du clan, durées et réglages (`minuteur.utiliser`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/minuteurs", tag = "minuteurs", operation_id = "getTimers",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Tableau des minuteurs", body = TimerBoard),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn show(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require(&guild, Perm::MinuteurUtiliser)?;
    let gid = guild_id.to_string();
    let me = session.viewer.id.to_string();
    let members = Members::new(&ctx, guild_id);
    let upgrades = service::upgrades(&ctx.db, &gid, &me).await?;
    let durations = service::durations(&ctx.db, &gid).await?;
    let board = TimerBoard {
        mine: service::mine(&ctx.db, &gid, &me).await?.iter().map(|t| view(&members, &me, t)).collect(),
        clan: service::clan(&ctx.db, &gid).await?.iter().map(|t| view(&members, &me, t)).collect(),
        kinds: Kind::ALL
            .iter()
            .map(|kind| TimerKindChoice {
                kind: (*kind).into(),
                label: kind.label().to_owned(),
                seconds: duration(*kind, &upgrades, &durations).as_secs(),
            })
            .collect(),
        upgrades: upgrades.into(),
        settings: Setting::ALL.iter().map(|s| setting_view(*s, durations.get(*s))).collect(),
        can_manage: session.can(guild_id, Perm::MinuteurRegler),
        max_active: MAX_ACTIVE as i64,
    };
    Ok(json(&board))
}

/// Minuteur à lancer.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TimerCreate {
    pub kind: TimerKind,
    /// 40 caractères au plus ; défaut : le type.
    pub name: Option<String>,
    /// Durée à la main, 1 à 1440 ; défaut : calculée (améliorations, réglages).
    pub minutes: Option<i64>,
}

/// Lance un minuteur ; message privé avec « Relancer » à l'échéance.
#[utoipa::path(
    post, path = "/api/guilds/{guild}/minuteurs", tag = "minuteurs", operation_id = "startTimer",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = TimerCreate,
    responses(
        (status = 201, description = "Minuteur lancé", body = TimerView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 409, description = "Trop de minuteurs en cours", body = super::ErrorBody),
        (status = 422, description = "Nom ou durée invalide, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn start(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(body): JsonBody<TimerCreate>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::MinuteurUtiliser)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let me = session.viewer.id.to_string();
    let timer = actions::start(&ctx, &guild_id.to_string(), &me, body.kind.into(), body.name.as_deref(), body.minutes)
        .await?
        .map_err(|message| {
            if message == too_many() {
                ApiError::new(StatusCode::CONFLICT, message)
            } else {
                ApiError::invalid(message)
            }
        })?;
    Ok(created(&one(&ctx, &session, guild_id, &timer)))
}

/// Arrête un de ses minuteurs (en cours ou terminé).
#[utoipa::path(
    delete, path = "/api/guilds/{guild}/minuteurs/{timer}", tag = "minuteurs", operation_id = "stopTimer",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("timer" = String, Path, description = "Identifiant du minuteur"),
    ),
    responses(
        (status = 204, description = "Minuteur arrêté"),
        (status = 403, description = "Pas membre du serveur", body = super::ErrorBody),
        (status = 404, description = "Minuteur introuvable ou pas à soi", body = super::ErrorBody),
    )
)]
pub async fn stop(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, timer)): Path<(String, String)>,
) -> ApiResult {
    // Arrêter un de ses minuteurs n'enregistre rien : permis à tout membre du serveur, même sans rang
    // (un ancien membre arrête les messages privés de ses minuteurs).
    let guild_id = session.member_of(&guild)?;
    let me = session.viewer.id.to_string();
    actions::stop(&ctx, &guild_id.to_string(), &me, &timer).await?.map_err(ApiError::not_found)?;
    Ok(no_content())
}

/// Relance un de ses minuteurs à partir de maintenant.
#[utoipa::path(
    post, path = "/api/guilds/{guild}/minuteurs/{timer}/relance", tag = "minuteurs", operation_id = "relaunchTimer",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("timer" = String, Path, description = "Identifiant du minuteur"),
    ),
    responses(
        (status = 200, description = "Minuteur relancé", body = TimerView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Minuteur introuvable ou pas à soi", body = super::ErrorBody),
        (status = 409, description = "Trop de minuteurs en cours", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn relaunch(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, timer)): Path<(String, String)>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::MinuteurUtiliser)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let me = session.viewer.id.to_string();
    let timer = actions::relaunch(&ctx, &guild_id.to_string(), &me, &timer).await?.map_err(|message| {
        if message == too_many() { ApiError::new(StatusCode::CONFLICT, message) } else { ApiError::not_found(message) }
    })?;
    Ok(json(&one(&ctx, &session, guild_id, &timer)))
}

/// Mémorise ses améliorations (les minuteurs en cours gardent leur échéance).
#[utoipa::path(
    put, path = "/api/guilds/{guild}/minuteurs/ameliorations", tag = "minuteurs", operation_id = "saveTimerUpgrades",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = TimerUpgrades,
    responses(
        (status = 200, description = "Améliorations mémorisées", body = TimerUpgrades),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 422, description = "Réacteur ou outils hors bornes, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn save_upgrades(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(body): JsonBody<TimerUpgrades>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::MinuteurUtiliser)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let me = session.viewer.id.to_string();
    actions::save_upgrades(&ctx, &guild_id.to_string(), &me, &body.into()).await?.map_err(ApiError::invalid)?;
    Ok(json(&body))
}

/// Nouvelle valeur d'un réglage.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TimerSettingInput {
    pub value: i64,
}

/// Change une durée de référence du serveur (`minuteur.regler`), journalisé.
#[utoipa::path(
    put, path = "/api/guilds/{guild}/minuteurs/reglages/{key}", tag = "minuteurs", operation_id = "saveTimerSetting",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("key" = String, Path, description = "Clé du réglage (`culture`, `labo.reacteur2`…)"),
    ),
    request_body = TimerSettingInput,
    responses(
        (status = 200, description = "Réglage changé", body = TimerSettingView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Réglage inconnu", body = super::ErrorBody),
        (status = 422, description = "Valeur hors bornes, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn save_setting(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, key)): Path<(String, String)>,
    JsonBody(body): JsonBody<TimerSettingInput>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::MinuteurRegler)?;
    let setting = Setting::from_key(&key).ok_or_else(|| ApiError::not_found("Ce réglage n'existe pas."))?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let me = session.viewer.id.to_string();
    let (before, after) = actions::set_setting(&ctx, &guild_id.to_string(), setting, body.value, &me)
        .await?
        .map_err(ApiError::invalid)?;
    record(
        &ctx,
        &session,
        guild_id,
        Entry::new(Action::MinuteurReglage, None, views::journal_setting(setting, before, after)),
    )
    .await;
    Ok(json(&setting_view(setting, after)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_keep_their_meaning_between_the_api_and_the_bot() {
        for kind in Kind::ALL {
            assert_eq!(Kind::from(TimerKind::from(kind)), kind);
        }
        assert_eq!(serde_json::to_value(TimerKind::Congelateur).unwrap(), "congelateur");
    }
}
