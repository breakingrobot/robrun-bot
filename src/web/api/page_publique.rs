//! Page publique du clan : lecture sans connexion (`/api/public/{guild}`),
//! réglages réservés à `site.page_publique` (admins par défaut), journalisés.
//!
//! La réponse publique est une liste blanche de champs : nom, logo, texte,
//! effectif (un nombre) et lien « Postuler ». Page désactivée, jamais réglée
//! ou serveur inconnu : la même erreur 404.

use super::{
    ApiError, ApiResult, JsonBody, MemberRef, Members, Session,
    clan::{record, require_rank},
    iso_db, json, parse_guild,
};
use crate::{
    context::{Context, Ctx},
    discord::members as discord_members,
    modules::{
        audit::{Action, Entry},
        page_publique::{self, Draft, Settings, service},
        permissions::{Perm, service as permissions},
    },
    util::time::DbTime,
};
use axum::{
    Router,
    extract::{Path, State},
    routing::get,
};
use serde::{Deserialize, Serialize};
use twilight_model::id::{Id, marker::GuildMarker};
use utoipa::ToSchema;

/// Message unique pour une page absente ou désactivée : rien ne dit si le serveur existe.
const NOT_FOUND: &str = "Cette page n'existe pas ou n'est pas publiée.";

pub fn routes() -> Router<Context> {
    Router::new().route("/public/{guild}", get(show)).route("/guilds/{guild}/page-publique", get(settings).put(update))
}

/// Page publique d'un clan, telle que tout le monde la voit.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicPage {
    pub name: String,
    #[schema(required = true)]
    pub logo_url: Option<String>,
    #[schema(required = true)]
    pub text: Option<String>,
    /// Nombre de membres du clan (rang Soldat et plus) ; `null` : masqué.
    #[schema(required = true)]
    pub headcount: Option<i64>,
    /// Invitation Discord du bouton « Postuler » ; `null` : pas de bouton.
    #[schema(required = true)]
    pub apply_url: Option<String>,
}

/// Réglages de la page publique, pour l'éditeur.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicPageSettings {
    pub enabled: bool,
    pub name: String,
    pub logo_url: String,
    pub text: String,
    pub show_headcount: bool,
    pub apply_url: String,
    /// Valeurs par défaut : nom et icône du serveur Discord.
    pub guild_name: String,
    #[schema(required = true)]
    pub guild_icon_url: Option<String>,
    /// Effectif actuel du clan, affiché si `showHeadcount`.
    pub headcount: i64,
    /// Adresse de la page sur le site.
    pub public_path: String,
    #[schema(required = true)]
    pub updated_at: Option<String>,
    #[schema(required = true)]
    pub updated_by: Option<MemberRef>,
}

/// Nouveaux réglages : remplacent tous les précédents (champ vide : valeur par défaut).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicPageUpdate {
    pub enabled: bool,
    pub name: String,
    pub logo_url: String,
    pub text: String,
    pub show_headcount: bool,
    pub apply_url: String,
}

impl From<PublicPageUpdate> for Draft {
    fn from(update: PublicPageUpdate) -> Self {
        Self {
            enabled: update.enabled,
            name: update.name,
            logo_url: update.logo_url,
            text: update.text,
            show_headcount: update.show_headcount,
            apply_url: update.apply_url,
        }
    }
}

/// Nom du serveur Discord, lu dans le cache.
fn guild_name(ctx: &Ctx, guild_id: Id<GuildMarker>) -> String {
    ctx.cache.guild(guild_id).map(|g| g.name().to_owned()).unwrap_or_else(|| "Clan".to_owned())
}

/// Effectif du clan d'après les membres du serveur en cache.
async fn headcount(ctx: &Ctx, guild_id: Id<GuildMarker>) -> ApiResult<i64> {
    let roles = permissions::roles(&ctx.db, &guild_id.to_string()).await?;
    let held: Vec<Vec<String>> = ctx
        .cache
        .guild_members(guild_id)
        .map(|ids| {
            ids.iter()
                .filter_map(|id| ctx.cache.member(guild_id, *id))
                .map(|member| member.roles().iter().map(ToString::to_string).collect())
                .collect()
        })
        .unwrap_or_default();
    Ok(page_publique::headcount(&roles, held.iter().map(Vec::as_slice)))
}

/// Page publique d'un clan, sans connexion. Désactivée : 404.
#[utoipa::path(
    get, path = "/api/public/{guild}", tag = "public", operation_id = "getPublicPage",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Page publique", body = PublicPage),
        (status = 404, description = "Page absente ou désactivée", body = super::ErrorBody),
    )
)]
pub async fn show(State(ctx): State<Context>, Path(guild): Path<String>) -> ApiResult {
    let guild_id = parse_guild(&guild).map_err(|_| ApiError::not_found(NOT_FOUND))?;
    if !ctx.config.is_guild_allowed(guild_id) || ctx.cache.guild(guild_id).is_none() {
        return Err(ApiError::not_found(NOT_FOUND));
    }
    let Some(stored) = service::get(&ctx.db, &guild_id.to_string()).await?.filter(|s| s.enabled) else {
        return Err(ApiError::not_found(NOT_FOUND));
    };
    let headcount = if stored.show_headcount { Some(headcount(&ctx, guild_id).await?) } else { None };
    Ok(json(&PublicPage {
        name: stored.name.unwrap_or_else(|| guild_name(&ctx, guild_id)),
        logo_url: stored.logo_url.or_else(|| discord_members::guild_icon_url(&ctx, guild_id)),
        text: stored.text,
        headcount,
        apply_url: stored.apply_url,
    }))
}

async fn build(ctx: &Ctx, guild_id: Id<GuildMarker>) -> ApiResult<PublicPageSettings> {
    let stored = service::get(&ctx.db, &guild_id.to_string()).await?;
    let settings = stored.as_ref().map(service::Stored::settings).unwrap_or(Settings {
        // Jamais réglée : l'effectif est proposé, la page reste désactivée.
        show_headcount: true,
        ..Settings::default()
    });
    let members = Members::new(ctx, guild_id);
    Ok(PublicPageSettings {
        enabled: settings.enabled,
        name: settings.name.unwrap_or_default(),
        logo_url: settings.logo_url.unwrap_or_default(),
        text: settings.text.unwrap_or_default(),
        show_headcount: settings.show_headcount,
        apply_url: settings.apply_url.unwrap_or_default(),
        guild_name: guild_name(ctx, guild_id),
        guild_icon_url: discord_members::guild_icon_url(ctx, guild_id),
        headcount: headcount(ctx, guild_id).await?,
        public_path: format!("/clan/{guild_id}"),
        updated_at: stored.as_ref().map(|s| iso_db(s.updated_at)),
        updated_by: stored.as_ref().map(|s| members.get(&s.updated_by)),
    })
}

/// Réglages de la page publique (`site.page_publique`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/page-publique", tag = "public", operation_id = "getPublicPageSettings",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Réglages", body = PublicPageSettings),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn settings(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require(&guild, Perm::PagePublique)?;
    Ok(json(&build(&ctx, guild_id).await?))
}

/// Active, désactive ou rédige la page publique (`site.page_publique`), journalisé.
#[utoipa::path(
    put, path = "/api/guilds/{guild}/page-publique", tag = "public", operation_id = "updatePublicPage",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = PublicPageUpdate,
    responses(
        (status = 200, description = "Réglages à jour", body = PublicPageSettings),
        (status = 400, description = "Requête invalide", body = super::ErrorBody),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 422, description = "Saisie refusée", body = super::ErrorBody),
    )
)]
pub async fn update(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(update): JsonBody<PublicPageUpdate>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::PagePublique)?;
    require_rank(&session, guild_id)?;
    let settings = Draft::from(update).check().map_err(ApiError::invalid)?;
    let by = session.viewer.id.to_string();
    service::save(&ctx.db, &guild_id.to_string(), &settings, &by, DbTime::now()).await?;
    record(&ctx, &session, guild_id, Entry::new(Action::PagePublique, None, page_publique::summary(&settings))).await;
    Ok(json(&build(&ctx, guild_id).await?))
}
