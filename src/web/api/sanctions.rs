//! Sanctions : historique (par membre ou récent), avertissement ou note, levée.
//!
//! Mêmes parcours que `/sanction` (`modules::sanctions::actions`) : mêmes
//! refus, même message privé, même événement en direct ; tout est journalisé.
//! Le droit passe par le niveau de l'action ou par le rôle Modo (membres du clan).

use super::{
    ApiError, ApiQuery, ApiResult, JsonBody, MemberRef, Members, Session, clan::record, created, iso_db, json,
    require_member,
};
use crate::{
    context::Ctx,
    discord::members::display_name,
    modules::{
        audit::{Action, Entry},
        permissions::Perm,
        sanctions::{
            self as rules, Kind, actions, journal_created, journal_lifted,
            service::{self, Person, Sanction},
        },
    },
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use twilight_model::id::{
    Id,
    marker::{GuildMarker, UserMarker},
};
use utoipa::{IntoParams, ToSchema};

use crate::context::Context;

/// Sanctions montrées sans filtre ; pour un membre, tout son historique (borné).
const RECENT_LIMIT: i64 = 50;
const MEMBER_LIMIT: i64 = 500;

/// Nature d'une sanction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SanctionKind {
    Avertissement,
    Note,
}

impl From<Kind> for SanctionKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Warning => Self::Avertissement,
            Kind::Note => Self::Note,
        }
    }
}

impl From<SanctionKind> for Kind {
    fn from(kind: SanctionKind) -> Self {
        match kind {
            SanctionKind::Avertissement => Self::Warning,
            SanctionKind::Note => Self::Note,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SanctionView {
    pub id: String,
    pub member: MemberRef,
    pub kind: SanctionKind,
    pub reason: String,
    pub author: MemberRef,
    pub created_at: String,
    /// Avertissement : message privé remis (`true`), refusé (`false`), pas envoyé (`null`).
    #[schema(required = true)]
    pub notified: Option<bool>,
    #[schema(required = true)]
    pub lifted_at: Option<String>,
    #[schema(required = true)]
    pub lifted_by: Option<MemberRef>,
    #[schema(required = true)]
    pub lift_reason: Option<String>,
    /// La personne connectée peut lever cette sanction.
    pub can_lift: bool,
}

/// Décompte d'un membre sanctionné.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SanctionMemberView {
    pub member: MemberRef,
    pub active_warnings: i64,
    pub notes: i64,
    pub lifted: i64,
    pub last_at: String,
}

/// Page des sanctions.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SanctionBoard {
    /// Avertir, noter, lever (`sanction.gerer` ou rôle Modo, membre du clan).
    pub can_manage: bool,
    /// Membres sanctionnés, du plus récemment sanctionné au plus ancien. Aucune exclusion automatique.
    pub members: Vec<SanctionMemberView>,
    /// Sanctions du membre demandé, sinon les plus récentes du serveur.
    pub sanctions: Vec<SanctionView>,
    /// Membres du clan qu'on peut sanctionner (soi-même exclu), par nom ; vide sans droit de gérer.
    pub candidates: Vec<MemberRef>,
}

/// Droit `perm` sur le serveur (le rôle Modo compte, voir `Grants::can`) ; gérer en plus (membre du clan) ?
fn rights(session: &Session, raw: &str, perm: Perm) -> ApiResult<(Id<GuildMarker>, bool)> {
    let guild_id = session.require(raw, perm)?;
    // Gérer, c'est enregistrer en son nom : il faut aussi faire partie du clan.
    let in_group = session.access.guild(guild_id).is_some_and(|g| g.in_group());
    Ok((guild_id, in_group && session.can(guild_id, Perm::SanctionGerer)))
}

fn view(members: Members, sanction: &Sanction, me: &str, manage: bool) -> SanctionView {
    SanctionView {
        id: sanction.id.clone(),
        member: members.get_or(&sanction.user_id, Some(&sanction.user_name)),
        kind: sanction.kind().into(),
        reason: sanction.reason.clone(),
        author: members.get_or(&sanction.author_id, Some(&sanction.author_name)),
        created_at: iso_db(sanction.created_at),
        notified: sanction.notified,
        lifted_at: sanction.lifted_at.map(iso_db),
        lifted_by: sanction.lifted_by_id.as_deref().map(|id| members.get_or(id, sanction.lifted_by_name.as_deref())),
        lift_reason: sanction.lift_reason.clone(),
        can_lift: manage && rules::lift_refusal(sanction, me).is_none(),
    }
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SanctionQuery {
    /// Identifiant Discord d'un membre : tout son historique.
    membre: Option<String>,
}

/// Historique des sanctions (`sanction.voir` ou rôle Modo).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/sanctions", tag = "sanctions", operation_id = "getSanctions",
    params(("guild" = String, Path, description = "Identifiant du serveur"), SanctionQuery),
    responses(
        (status = 200, description = "Sanctions", body = SanctionBoard),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn show(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    ApiQuery(query): ApiQuery<SanctionQuery>,
) -> ApiResult {
    let (guild_id, manage) = rights(&session, &guild, Perm::SanctionVoir)?;
    let guild = guild_id.to_string();
    let member = query.membre.as_deref().map(str::trim).filter(|m| !m.is_empty());
    let limit = if member.is_some() { MEMBER_LIMIT } else { RECENT_LIMIT };
    let members = Members::new(&ctx, guild_id);
    let me = session.viewer.id.to_string();
    let sanctions = service::list(&ctx.db, &guild, member, limit).await?;
    let tallies = service::tallies(&ctx.db, &guild).await?;
    Ok(json(&SanctionBoard {
        can_manage: manage,
        members: tallies
            .into_iter()
            .filter(|t| member.is_none_or(|m| m == t.user_id))
            .map(|t| SanctionMemberView {
                member: members.get_or(&t.user_id, Some(&t.user_name)),
                active_warnings: t.active_warnings,
                notes: t.notes,
                lifted: t.lifted,
                last_at: iso_db(t.last_at),
            })
            .collect(),
        sanctions: sanctions.iter().map(|s| view(members, s, &me, manage)).collect(),
        candidates: if manage { candidates(&ctx, guild_id, &me).await? } else { Vec::new() },
    }))
}

/// Membres du clan connus du bot, sauf `me`, par nom.
async fn candidates(ctx: &Ctx, guild_id: Id<GuildMarker>, me: &str) -> ApiResult<Vec<MemberRef>> {
    let roles = crate::modules::permissions::service::roles(&ctx.db, &guild_id.to_string()).await?;
    let members = Members::new(ctx, guild_id);
    let mut list: Vec<MemberRef> = super::membres::clan_members(ctx, guild_id, &roles)
        .into_iter()
        .filter(|id| id != me)
        .map(|id| members.get(&id))
        .collect();
    list.sort_by_key(|m| m.name.to_lowercase());
    Ok(list)
}

/// Sanction à enregistrer.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SanctionCreate {
    /// Identifiant Discord du membre (du clan).
    pub user_id: String,
    pub kind: SanctionKind,
    /// Motif, 1 000 caractères au plus.
    pub reason: String,
    /// Avertissement : prévenir le membre en message privé. Ignoré pour une note.
    pub notify: bool,
}

/// Nom affiché d'un membre, d'après le cache.
fn name_of(ctx: &Ctx, guild_id: Id<GuildMarker>, user_id: Id<UserMarker>) -> String {
    display_name(ctx, guild_id, user_id).unwrap_or_else(|| user_id.to_string())
}

/// Avertit ou note un membre du clan (`sanction.gerer` ou rôle Modo).
#[utoipa::path(
    post, path = "/api/guilds/{guild}/sanctions", tag = "sanctions", operation_id = "createSanction",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = SanctionCreate,
    responses(
        (status = 201, description = "Sanction enregistrée", body = SanctionView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 422, description = "Motif invalide, soi-même, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn create(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(body): JsonBody<SanctionCreate>,
) -> ApiResult {
    let (guild_id, manage) = rights(&session, &guild, Perm::SanctionGerer)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let target_id = super::parse_user(&body.user_id)?;
    require_member(&ctx, guild_id, target_id).await?;
    let (target_key, me) = (target_id.to_string(), session.viewer.id.to_string());
    let (target_name, my_name) = (name_of(&ctx, guild_id, target_id), session.actor_name(&ctx, guild_id));
    let kind = Kind::from(body.kind);
    let sanction = actions::sanction(
        &ctx,
        guild_id,
        Person { id: &target_key, name: &target_name },
        kind,
        &body.reason,
        Person { id: &me, name: &my_name },
        body.notify,
    )
    .await?
    .map_err(ApiError::invalid)?;
    let action = if kind == Kind::Warning { Action::SanctionWarn } else { Action::SanctionNote };
    record(&ctx, &session, guild_id, Entry::new(action, Some(target_key), journal_created(&sanction))).await;
    Ok(created(&view(Members::new(&ctx, guild_id), &sanction, &me, manage)))
}

/// Levée d'une sanction.
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SanctionLift {
    /// Pourquoi, 500 caractères au plus (facultatif).
    pub reason: Option<String>,
}

/// Lève une sanction active (`sanction.gerer` ou rôle Modo) ; jamais celle qui vise la personne connectée.
#[utoipa::path(
    post, path = "/api/guilds/{guild}/sanctions/{sanction}/levee", tag = "sanctions", operation_id = "liftSanction",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("sanction" = String, Path, description = "Identifiant de la sanction"),
    ),
    request_body = SanctionLift,
    responses(
        (status = 200, description = "Sanction levée", body = SanctionView),
        (status = 403, description = "Droit insuffisant, ou sanction qui te vise", body = super::ErrorBody),
        (status = 404, description = "Sanction introuvable", body = super::ErrorBody),
        (status = 409, description = "Déjà levée", body = super::ErrorBody),
        (status = 422, description = "Motif trop long, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn lift(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, sanction)): Path<(String, String)>,
    JsonBody(body): JsonBody<SanctionLift>,
) -> ApiResult {
    let (guild_id, manage) = rights(&session, &guild, Perm::SanctionGerer)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let (me, my_name) = (session.viewer.id.to_string(), session.actor_name(&ctx, guild_id));
    let lifted = actions::lift(&ctx, guild_id, &sanction, Person { id: &me, name: &my_name }, body.reason.as_deref())
        .await?
        .map_err(|message| match message.as_str() {
            rules::NO_SANCTION => ApiError::not_found(message),
            rules::ALREADY_LIFTED => ApiError::new(StatusCode::CONFLICT, message),
            rules::SELF_LIFT => ApiError::forbidden(message),
            _ => ApiError::invalid(message),
        })?;
    record(
        &ctx,
        &session,
        guild_id,
        Entry::new(Action::SanctionLift, Some(lifted.user_id.clone()), journal_lifted(&lifted)),
    )
    .await;
    Ok(json(&view(Members::new(&ctx, guild_id), &lifted, &me, manage)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_keep_their_meaning_between_the_api_and_the_bot() {
        for kind in Kind::ALL {
            assert_eq!(Kind::from(SanctionKind::from(kind)), kind);
            assert_eq!(serde_json::to_value(SanctionKind::from(kind)).unwrap(), kind.code());
        }
    }
}
