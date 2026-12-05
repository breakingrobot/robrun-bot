//! Annonces Steam du jeu : historique (`annonces.voir`) et résumé d'un Lead
//! (`annonces.gerer`). Les annonces du staff sont dans `annonces_staff`.
//!
//! Même parcours que `/annonces resume` (`modules::annonces::actions`) : le
//! message Discord et le direct suivent, le résumé est journalisé.

use super::{
    ApiError, ApiResult, JsonBody, MemberRef, Members, RoleRef, Session,
    annonces_staff::{self, ChannelRef, StaffAnnonceView},
    clan::record,
    iso_db, json, require_member,
};
use crate::{
    context::{Context, Ctx},
    modules::{
        annonces::{
            actions, bbcode, config,
            service::{self, Annonce, Status},
            steam_url, views,
        },
        audit::{Action, Entry},
        permissions::Perm,
    },
    web::markdown,
};
use axum::{
    Router,
    extract::{Path, State},
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};
use twilight_model::id::{Id, marker::GuildMarker};
use utoipa::ToSchema;

/// Annonces montrées sur la page (les plus récentes).
const HISTORY_LIMIT: i64 = 50;

pub fn routes() -> Router<Context> {
    Router::new()
        .route("/guilds/{guild}/annonces", get(show))
        .route("/guilds/{guild}/annonces/{annonce}/resume", put(summarize))
        .route("/guilds/{guild}/annonces/publier", post(annonces_staff::publish))
}

/// Où en est une annonce.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AnnonceStatus {
    /// Relevée, pas encore publiée (Discord refusait, ou relevé en cours).
    APublier,
    Publiee,
    /// Antérieure au réglage du salon : gardée sans message.
    Historique,
}

impl From<Status> for AnnonceStatus {
    fn from(status: Status) -> Self {
        match status {
            Status::ToPublish => Self::APublier,
            Status::Published => Self::Publiee,
            Status::History => Self::Historique,
        }
    }
}

/// Une annonce Steam du jeu.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AnnonceView {
    pub id: String,
    pub title: String,
    /// Annonce sur Steam.
    pub url: String,
    pub author: String,
    pub published_at: String,
    pub status: AnnonceStatus,
    /// Message publié sur Discord.
    #[schema(required = true)]
    pub message_url: Option<String>,
    /// Patch note convertie, en HTML sûr (texte échappé).
    pub body_html: String,
    /// Première image de l'annonce.
    #[schema(required = true)]
    pub image_url: Option<String>,
    /// Résumé d'un Lead.
    #[schema(required = true)]
    pub summary: Option<String>,
    #[schema(required = true)]
    pub summary_by: Option<MemberRef>,
    #[schema(required = true)]
    pub summary_at: Option<String>,
}

/// Page des annonces.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AnnoncesBoard {
    /// La plus récente d'abord.
    pub items: Vec<AnnonceView>,
    /// `annonces.gerer` et du clan : rédiger les résumés.
    pub can_manage: bool,
    /// Un salon de publication est réglé (sinon rien n'est relevé).
    pub channel_configured: bool,
    /// `annonces.publier` et du clan : publier une annonce du staff.
    pub can_publish: bool,
    /// Salons où le bot peut publier (vide sans `canPublish`).
    pub publish_channels: Vec<ChannelRef>,
    /// Rôles mentionnables proposés à la mention, hors rôles gérés (vide sans `canPublish`).
    pub mention_roles: Vec<RoleRef>,
    /// Annonces du staff des salons que la personne voit, la plus récente d'abord.
    pub staff_items: Vec<StaffAnnonceView>,
}

fn view(members: &Members<'_>, annonce: &Annonce) -> AnnonceView {
    let converted = bbcode::to_markdown(&annonce.contents);
    AnnonceView {
        id: annonce.id.clone(),
        title: annonce.title.clone(),
        url: steam_url(&annonce.url),
        author: annonce.author.clone(),
        published_at: iso_db(annonce.published_at),
        status: annonce.status().into(),
        message_url: annonce.message_url(),
        body_html: markdown::render(&converted.markdown, &markdown::NoResolver),
        image_url: converted.image,
        summary: annonce.summary.clone(),
        summary_by: annonce.summary_by.as_deref().map(|user| members.get(user)),
        summary_at: annonce.summary_at.map(iso_db),
    }
}

async fn can_manage(ctx: &Ctx, session: &Session, guild_id: Id<GuildMarker>) -> ApiResult<bool> {
    // Un admin hors du clan regarde : il ne rédige rien en son nom.
    Ok(session.can(guild_id, Perm::AnnoncesGerer)
        && crate::modules::permissions::in_group(ctx, guild_id, session.viewer.id).await?)
}

/// Historique des annonces Steam du jeu et des annonces du staff (`annonces.voir`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/annonces", tag = "annonces", operation_id = "getAnnonces",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Annonces du serveur", body = AnnoncesBoard),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn show(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require(&guild, Perm::AnnoncesVoir)?;
    let gid = guild_id.to_string();
    let members = Members::new(&ctx, guild_id);
    let items = service::list(&ctx.db, &gid, HISTORY_LIMIT).await?.iter().map(|a| view(&members, a)).collect();
    let staff = annonces_staff::board(&ctx, &session, guild_id).await?;
    Ok(json(&AnnoncesBoard {
        items,
        can_manage: can_manage(&ctx, &session, guild_id).await?,
        channel_configured: config::get(&ctx.db, &gid).await?.channel_id.is_some(),
        can_publish: staff.can_publish,
        publish_channels: staff.publish_channels,
        mention_roles: staff.mention_roles,
        staff_items: staff.items,
    }))
}

/// Résumé saisi ; vide : retire le résumé.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AnnonceSummaryInput {
    /// 1000 caractères au plus.
    pub summary: String,
}

/// Rédige, corrige ou retire le résumé d'une annonce (`annonces.gerer`, membre du clan).
#[utoipa::path(
    put, path = "/api/guilds/{guild}/annonces/{annonce}/resume", tag = "annonces", operation_id = "summarizeAnnonce",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("annonce" = String, Path, description = "Identifiant de l'annonce"),
    ),
    request_body = AnnonceSummaryInput,
    responses(
        (status = 200, description = "Annonce à jour", body = AnnonceView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Annonce introuvable", body = super::ErrorBody),
        (status = 422, description = "Résumé trop long, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn summarize(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, annonce)): Path<(String, String)>,
    JsonBody(body): JsonBody<AnnonceSummaryInput>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::AnnoncesGerer)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let me = session.viewer.id.to_string();
    let annonce =
        actions::summarize(&ctx, &guild_id.to_string(), &annonce, &body.summary, &me).await?.map_err(|message| {
            if message == actions::NO_ANNONCE {
                ApiError::not_found("Annonce introuvable.")
            } else {
                ApiError::invalid(message)
            }
        })?;
    record(&ctx, &session, guild_id, Entry::new(Action::AnnonceResume, None, views::journal_summary(&annonce))).await;
    Ok(json(&view(&Members::new(&ctx, guild_id), &annonce)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_read_the_same_on_the_site() {
        assert_eq!(serde_json::to_value(AnnonceStatus::from(Status::ToPublish)).unwrap(), "a_publier");
        assert_eq!(serde_json::to_value(AnnonceStatus::from(Status::Published)).unwrap(), "publiee");
        assert_eq!(serde_json::to_value(AnnonceStatus::from(Status::History)).unwrap(), "historique");
    }
}
