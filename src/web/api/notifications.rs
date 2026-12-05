//! Notifications personnelles : réglages de la personne connectée (type par
//! type, heures de silence) et défauts du serveur fixés par le staff.
//!
//! Mêmes règles que `/notifications` (`modules::notifications`) : types
//! imposés refusés, réglages personnels au seul nom d'un membre du clan,
//! défauts journalisés.

use super::{ApiError, ApiResult, JsonBody, Session, clan::record, json, require_member};
use crate::{
    context::{Context, Ctx},
    events::Topic,
    modules::{
        audit::{Action, Entry},
        notifications::{
            self, Delivery, IMPOSED, Kind, QuietHours, UNKNOWN_KIND, commands::journal_default, effective, service,
        },
        permissions::Perm,
    },
    util::time::DbTime,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use twilight_model::id::{Id, marker::GuildMarker};
use utoipa::ToSchema;

/// Façon de prévenir.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotificationDelivery {
    Dm,
    Mention,
    Off,
}

impl From<Delivery> for NotificationDelivery {
    fn from(delivery: Delivery) -> Self {
        match delivery {
            Delivery::Dm => Self::Dm,
            Delivery::Mention => Self::Mention,
            Delivery::Off => Self::Off,
        }
    }
}

impl From<NotificationDelivery> for Delivery {
    fn from(delivery: NotificationDelivery) -> Self {
        match delivery {
            NotificationDelivery::Dm => Self::Dm,
            NotificationDelivery::Mention => Self::Mention,
            NotificationDelivery::Off => Self::Off,
        }
    }
}

/// Un type de notification et son réglage pour la personne connectée.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NotificationKindView {
    /// Code stable (`raid`, `equipe_en_jeu`, `rappel_wipe`, `rappel_op`, `minuteur`, `mates`).
    pub kind: String,
    pub label: String,
    pub description: String,
    /// Imposé : toujours en message privé, ne se règle pas.
    pub imposed: bool,
    /// Choix de la personne ; `null` : elle suit le défaut du serveur.
    #[schema(required = true)]
    pub choice: Option<NotificationDelivery>,
    /// Défaut fixé par le staff ; `null` : défaut d'usine.
    #[schema(required = true)]
    pub staff_default: Option<NotificationDelivery>,
    pub factory_default: NotificationDelivery,
    /// Ce qui s'applique hors heures de silence.
    pub effective: NotificationDelivery,
}

/// Heures de silence, heure de Paris (« 23:00 » → « 07:30 », fin exclue).
#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct QuietHoursView {
    pub start: String,
    pub end: String,
}

/// Réglages des notifications de la personne connectée sur un serveur.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NotificationSettings {
    pub kinds: Vec<NotificationKindView>,
    #[schema(required = true)]
    pub quiet: Option<QuietHoursView>,
    /// Membre du clan : peut enregistrer ses réglages (un admin hors du clan regarde).
    pub can_adjust: bool,
    /// `notifications.defauts`.
    pub can_edit_defaults: bool,
}

async fn settings(ctx: &Ctx, session: &Session, guild_id: Id<GuildMarker>) -> ApiResult<NotificationSettings> {
    let (guild, me) = (guild_id.to_string(), session.viewer.id.to_string());
    let choices = service::choices(&ctx.db, &guild, &me).await?;
    let defaults = service::defaults(&ctx.db, &guild).await?;
    let kinds = Kind::ALL
        .into_iter()
        .map(|kind| {
            let (choice, staff) = (choices.get(&kind).copied(), defaults.get(&kind).copied());
            NotificationKindView {
                kind: kind.code().to_owned(),
                label: kind.label().to_owned(),
                description: kind.description().to_owned(),
                imposed: kind.imposed(),
                choice: choice.filter(|_| !kind.imposed()).map(Into::into),
                staff_default: staff.filter(|_| !kind.imposed()).map(Into::into),
                factory_default: kind.factory_default().into(),
                effective: effective(kind, choice, staff).0.into(),
            }
        })
        .collect();
    Ok(NotificationSettings {
        kinds,
        quiet: service::quiet(&ctx.db, &guild, &me).await?.map(|quiet| QuietHoursView {
            start: notifications::clock(quiet.start),
            end: notifications::clock(quiet.end),
        }),
        can_adjust: crate::modules::permissions::in_group(ctx, guild_id, session.viewer.id).await?,
        can_edit_defaults: session.can(guild_id, Perm::NotificationsDefauts),
    })
}

/// Type réglable de l'adresse : inconnu (404) ou imposé (409).
fn adjustable(code: &str) -> ApiResult<Kind> {
    notifications::adjustable_kind(code).map_err(|message| match message.as_str() {
        IMPOSED => ApiError::new(StatusCode::CONFLICT, message),
        UNKNOWN_KIND => ApiError::not_found(message),
        _ => ApiError::invalid(message),
    })
}

/// Réglages de la personne connectée (`notifications.regler`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/notifications", tag = "notifications", operation_id = "getNotifications",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Réglages des notifications", body = NotificationSettings),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn show(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require(&guild, Perm::NotificationsRegler)?;
    Ok(json(&settings(&ctx, &session, guild_id).await?))
}

/// Façon voulue ; `null` : revenir au défaut.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NotificationChoiceInput {
    #[schema(required = true)]
    pub delivery: Option<NotificationDelivery>,
}

/// Règle un type pour la personne connectée (membre du clan).
#[utoipa::path(
    put, path = "/api/guilds/{guild}/notifications/types/{kind}", tag = "notifications",
    operation_id = "setNotificationChoice",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("kind" = String, Path, description = "Code du type de notification"),
    ),
    request_body = NotificationChoiceInput,
    responses(
        (status = 200, description = "Réglages à jour", body = NotificationSettings),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Type inconnu", body = super::ErrorBody),
        (status = 409, description = "Type imposé", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn set_choice(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, kind)): Path<(String, String)>,
    JsonBody(body): JsonBody<NotificationChoiceInput>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::NotificationsRegler)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let kind = adjustable(&kind)?;
    let me = session.viewer.id.to_string();
    let delivery = body.delivery.map(Into::into);
    service::set_choice(&ctx.db, &guild_id.to_string(), &me, kind, delivery, DbTime::now()).await?;
    Ok(json(&settings(&ctx, &session, guild_id).await?))
}

/// Règle les heures de silence de la personne connectée (membre du clan).
#[utoipa::path(
    put, path = "/api/guilds/{guild}/notifications/silence", tag = "notifications", operation_id = "setQuietHours",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = QuietHoursView,
    responses(
        (status = 200, description = "Réglages à jour", body = NotificationSettings),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 422, description = "Heures invalides, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn set_quiet(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(body): JsonBody<QuietHoursView>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::NotificationsRegler)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let quiet = QuietHours::parse(&body.start, &body.end).map_err(ApiError::invalid)?;
    let me = session.viewer.id.to_string();
    service::set_quiet(&ctx.db, &guild_id.to_string(), &me, Some(quiet), DbTime::now()).await?;
    Ok(json(&settings(&ctx, &session, guild_id).await?))
}

/// Retire les heures de silence de la personne connectée (membre du clan).
#[utoipa::path(
    delete, path = "/api/guilds/{guild}/notifications/silence", tag = "notifications",
    operation_id = "clearQuietHours",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Réglages à jour", body = NotificationSettings),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn clear_quiet(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require(&guild, Perm::NotificationsRegler)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let me = session.viewer.id.to_string();
    service::set_quiet(&ctx.db, &guild_id.to_string(), &me, None, DbTime::now()).await?;
    Ok(json(&settings(&ctx, &session, guild_id).await?))
}

/// Fixe le défaut du serveur pour un type (`notifications.defauts`), journalisé.
#[utoipa::path(
    put, path = "/api/guilds/{guild}/notifications/defauts/{kind}", tag = "notifications",
    operation_id = "setNotificationDefault",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("kind" = String, Path, description = "Code du type de notification"),
    ),
    request_body = NotificationChoiceInput,
    responses(
        (status = 200, description = "Réglages à jour", body = NotificationSettings),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Type inconnu", body = super::ErrorBody),
        (status = 409, description = "Type imposé", body = super::ErrorBody),
    )
)]
pub async fn set_default(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, kind)): Path<(String, String)>,
    JsonBody(body): JsonBody<NotificationChoiceInput>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::NotificationsDefauts)?;
    let kind = adjustable(&kind)?;
    let (gid, me) = (guild_id.to_string(), session.viewer.id.to_string());
    let delivery = body.delivery.map(Into::into);
    service::set_default(&ctx.db, &gid, kind, delivery, &me, DbTime::now()).await?;
    record(&ctx, &session, guild_id, Entry::new(Action::NotificationDefault, None, journal_default(kind, delivery)))
        .await;
    ctx.events.publish(&gid, Topic::Config);
    Ok(json(&settings(&ctx, &session, guild_id).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deliveries_keep_their_meaning_between_the_api_and_the_bot() {
        for delivery in Delivery::ALL {
            assert_eq!(Delivery::from(NotificationDelivery::from(delivery)), delivery);
            assert_eq!(serde_json::to_value(NotificationDelivery::from(delivery)).unwrap(), delivery.code());
        }
    }
}
