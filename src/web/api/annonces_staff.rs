//! Annonces libres du staff sur la page Annonces : historique (`annonces.voir`,
//! salons que la personne voit), publication (`annonces.publier`, membre du clan).
//!
//! Même parcours que `/annonces publier` (`modules::annonces::staff::publish`) :
//! même validation, même embed, même journal.

use super::{
    ApiError, ApiResult, JsonBody, MemberRef, Members, RoleRef, Session, clan::record, created, iso_db,
    permissions::guild_roles, require_member,
};
use crate::{
    context::{Context, Ctx},
    modules::{
        annonces::staff::{
            Draft, Mention, channel_problem, publish,
            service::{self, StaffAnnonce},
        },
        audit::{Action, Entry},
        permissions::Perm,
    },
    web::markdown,
};
use axum::extract::{Path, State};
use serde::{Deserialize, Serialize};
use twilight_model::{
    channel::ChannelType,
    guild::Permissions,
    id::{
        Id,
        marker::{ChannelMarker, GuildMarker, RoleMarker, UserMarker},
    },
};
use utoipa::ToSchema;

/// Annonces du staff montrées sur la page (les plus récentes).
const HISTORY_LIMIT: i64 = 20;

/// Salon Discord (nom lu dans le cache du bot).
#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ChannelRef {
    pub id: String,
    pub name: String,
}

/// Annonce du staff publiée par le bot.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StaffAnnonceView {
    pub id: String,
    pub title: String,
    /// Texte rendu (Markdown Discord), HTML sûr.
    pub body_html: String,
    /// Couleur du bandeau (0xRRGGBB).
    pub color: u32,
    #[schema(required = true)]
    pub image_url: Option<String>,
    /// Mention qui a accompagné l'annonce (`@here`, `@everyone`, `@Rôle`) ; aucune : `null`.
    #[schema(required = true)]
    pub mention: Option<String>,
    pub channel_id: String,
    #[schema(required = true)]
    pub channel_name: Option<String>,
    pub message_url: String,
    pub author: MemberRef,
    pub posted_at: String,
}

/// Ce que la page Annonces montre des annonces du staff.
pub struct StaffBoard {
    pub can_publish: bool,
    pub publish_channels: Vec<ChannelRef>,
    pub mention_roles: Vec<RoleRef>,
    pub items: Vec<StaffAnnonceView>,
}

fn channel_name(ctx: &Ctx, channel_id: Id<ChannelMarker>) -> Option<String> {
    ctx.cache.channel(channel_id)?.name.clone()
}

/// `user` voit ce salon du serveur sur Discord.
fn sees(ctx: &Ctx, guild_id: Id<GuildMarker>, user: Id<UserMarker>, channel_id: Id<ChannelMarker>) -> bool {
    ctx.cache.channel(channel_id).is_some_and(|c| c.guild_id == Some(guild_id))
        && ctx.cache.permissions().in_channel(user, channel_id).is_ok_and(|p| p.contains(Permissions::VIEW_CHANNEL))
}

fn mention_label(ctx: &Ctx, mention: Mention) -> Option<String> {
    match mention {
        Mention::None => None,
        Mention::Here => Some("@here".to_owned()),
        Mention::Everyone => Some("@everyone".to_owned()),
        Mention::Role(id) => {
            Some(ctx.cache.role(id).map_or_else(|| "@rôle supprimé".to_owned(), |r| format!("@{}", r.resource().name)))
        }
    }
}

fn view(ctx: &Ctx, members: &Members<'_>, annonce: &StaffAnnonce) -> StaffAnnonceView {
    StaffAnnonceView {
        id: annonce.id.clone(),
        title: annonce.title.clone(),
        body_html: markdown::render(&annonce.text, &markdown::NoResolver),
        color: u32::try_from(annonce.color).unwrap_or_default(),
        image_url: annonce.image_url.clone(),
        mention: mention_label(ctx, annonce.mention()),
        channel_id: annonce.channel_id.clone(),
        channel_name: annonce.channel_id.parse().ok().and_then(|id| channel_name(ctx, id)),
        message_url: annonce.message_url(),
        author: members.get(&annonce.author_id),
        posted_at: iso_db(annonce.posted_at),
    }
}

/// Salons où le bot peut publier et que `viewer` voit, dans l'ordre de Discord.
fn publish_channels(ctx: &Ctx, guild_id: Id<GuildMarker>, viewer: Id<UserMarker>) -> Vec<ChannelRef> {
    let Some(ids) = ctx.cache.guild_channels(guild_id) else { return Vec::new() };
    let mut channels: Vec<(i32, u64, ChannelRef)> = ids
        .iter()
        .filter_map(|id| ctx.cache.channel(*id))
        .filter(|c| matches!(c.kind, ChannelType::GuildText | ChannelType::GuildAnnouncement))
        .filter(|c| {
            let bot = ctx.cache.permissions().in_channel(ctx.bot_user_id, c.id).unwrap_or(Permissions::empty());
            channel_problem(bot, &Mention::None, false).is_none() && sees(ctx, guild_id, viewer, c.id)
        })
        .map(|c| {
            let name = c.name.clone().unwrap_or_else(|| c.id.to_string());
            (c.position.unwrap_or_default(), c.id.get(), ChannelRef { id: c.id.to_string(), name })
        })
        .collect();
    channels.sort_by_key(|(position, id, _)| (*position, *id));
    channels.into_iter().map(|(_, _, channel)| channel).collect()
}

/// Rôles proposés à la mention : mentionnables par tous, hors rôles gérés
/// par une intégration (bots, abonnements), le plus haut d'abord.
fn mention_roles(ctx: &Ctx, guild_id: Id<GuildMarker>) -> Vec<RoleRef> {
    guild_roles(ctx, guild_id)
        .into_iter()
        .filter(|role| {
            let cached = role.id.parse::<Id<RoleMarker>>().ok().and_then(|id| ctx.cache.role(id));
            cached.is_some_and(|cached| cached.resource().mentionable && !cached.resource().managed)
        })
        .collect()
}

/// Partie « annonces du staff » de la page Annonces.
pub async fn board(ctx: &Ctx, session: &Session, guild_id: Id<GuildMarker>) -> ApiResult<StaffBoard> {
    let viewer = session.viewer.id;
    // Un admin hors du clan regarde : il ne publie rien en son nom.
    let can_publish = session.can(guild_id, Perm::AnnoncesPublier)
        && crate::modules::permissions::in_group(ctx, guild_id, viewer).await?;
    let members = Members::new(ctx, guild_id);
    let items = service::list(&ctx.db, &guild_id.to_string(), HISTORY_LIMIT)
        .await?
        .iter()
        .filter(|a| a.channel_id.parse().is_ok_and(|id| sees(ctx, guild_id, viewer, id)))
        .map(|a| view(ctx, &members, a))
        .collect();
    Ok(StaffBoard {
        can_publish,
        publish_channels: if can_publish { publish_channels(ctx, guild_id, viewer) } else { Vec::new() },
        mention_roles: if can_publish { mention_roles(ctx, guild_id) } else { Vec::new() },
        items,
    })
}

/// Annonce à publier.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StaffAnnonceInput {
    pub channel_id: String,
    /// 256 caractères au plus.
    pub title: String,
    /// Markdown Discord, 4000 caractères au plus.
    pub text: String,
    /// Nom d'une couleur proposée ou `#RRGGBB` ; vide : bleu.
    #[serde(default)]
    pub color: String,
    /// Adresse `https://` ; vide : pas d'image.
    #[serde(default)]
    pub image_url: String,
    /// `aucune` (par défaut), `here`, `everyone` ou `role`.
    #[serde(default)]
    pub mention: String,
    /// Rôle mentionné avec `mention: role`.
    #[serde(default)]
    pub role_id: Option<String>,
}

/// Publie une annonce du staff au nom du bot (`annonces.publier`, membre du clan).
#[utoipa::path(
    post, path = "/api/guilds/{guild}/annonces/publier", tag = "annonces", operation_id = "publishStaffAnnonce",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = StaffAnnonceInput,
    responses(
        (status = 201, description = "Annonce publiée", body = StaffAnnonceView),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 422, description = "Saisie invalide, salon où le bot ne peut pas écrire, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn publish(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(body): JsonBody<StaffAnnonceInput>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::AnnoncesPublier)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let draft = Mention::parse(&body.mention, body.role_id.as_deref(), &guild_id.to_string())
        .and_then(|mention| Draft::parse(&body.title, &body.text, &body.color, &body.image_url, mention))
        .map_err(ApiError::invalid)?;
    let saved = publish::publish(&ctx, guild_id, &body.channel_id, &draft, session.viewer.id)
        .await?
        .map_err(ApiError::invalid)?;
    record(&ctx, &session, guild_id, Entry::new(Action::AnnoncePubliee, None, draft.journal(&saved.channel_id))).await;
    Ok(created(&view(&ctx, &Members::new(&ctx, guild_id), &saved)))
}
