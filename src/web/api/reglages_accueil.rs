//! Réglages de l'accueil (messages de bienvenue et de départ), page
//! Configuration du site : réservés à `accueil.regler` (« Gérer le serveur »
//! par défaut), journalisés comme `/config accueil`.
//!
//! Les réglages ne sont enregistrés au nom de personne : pas de garde membre,
//! comme pour `/config`. Chaque salon choisi doit être un salon textuel ou
//! d'annonces du serveur, d'après le cache du bot ; les droits manquants du bot
//! dans ces salons sont signalés (`postProblems`), sans bloquer l'enregistrement.

use super::{ApiError, ApiResult, JsonBody, Session, clan::record, iso_db, json};
use crate::{
    context::{Context, Ctx},
    discord::rights,
    modules::{
        accueil::{self, Draft, Settings, service},
        audit::{Action, Entry},
        permissions::Perm,
    },
    util::time::DbTime,
};
use axum::extract::{Path, State};
use serde::{Deserialize, Serialize};
use twilight_model::{
    channel::ChannelType,
    id::{Id, marker::GuildMarker},
};
use utoipa::ToSchema;

/// Salon proposé dans les listes du formulaire.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WelcomeChannel {
    pub id: String,
    pub name: String,
}

/// Réglages de l'accueil, pour le formulaire et l'aperçu (champ vide : non réglé).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WelcomeSettings {
    /// Salon des messages de bienvenue ; vide : pas de message de bienvenue.
    pub channel_id: String,
    /// Texte d'introduction ; vide : `defaultText`.
    pub text: String,
    pub image_url: String,
    pub rules_channel_id: String,
    pub apply_channel_id: String,
    pub general_channel_id: String,
    /// Salon des messages de départ ; vide : salon de bienvenue.
    pub leave_channel_id: String,
    pub leave_enabled: bool,
    /// Texte neutre utilisé quand `text` est vide.
    pub default_text: String,
    /// Pour l'aperçu : nom du serveur et nombre de membres.
    pub guild_name: String,
    #[schema(required = true)]
    pub member_count: Option<u64>,
    /// Salons textuels et d'annonces du serveur, dans l'ordre du serveur.
    pub channels: Vec<WelcomeChannel>,
    #[schema(required = true)]
    pub updated_at: Option<String>,
    /// Ce qui empêchera le bot de publier les messages réglés (droits manquants
    /// dans leur salon), comme `/config accueil` ; vide : rien à signaler.
    pub post_problems: Vec<String>,
}

/// Nouveaux réglages : remplacent tous les précédents (champ vide : non réglé).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WelcomeUpdate {
    pub channel_id: String,
    pub text: String,
    pub image_url: String,
    pub rules_channel_id: String,
    pub apply_channel_id: String,
    pub general_channel_id: String,
    pub leave_channel_id: String,
    pub leave_enabled: bool,
}

impl From<WelcomeUpdate> for Draft {
    fn from(update: WelcomeUpdate) -> Self {
        Self {
            channel_id: update.channel_id,
            text: update.text,
            image_url: update.image_url,
            rules_channel_id: update.rules_channel_id,
            apply_channel_id: update.apply_channel_id,
            general_channel_id: update.general_channel_id,
            leave_channel_id: update.leave_channel_id,
            leave_enabled: update.leave_enabled,
        }
    }
}

/// Salons où le bot peut publier l'accueil : textuels et d'annonces du serveur.
fn text_channels(ctx: &Ctx, guild_id: Id<GuildMarker>) -> Vec<WelcomeChannel> {
    let Some(ids) = ctx.cache.guild_channels(guild_id) else { return Vec::new() };
    let mut channels: Vec<(i32, u64, WelcomeChannel)> = ids
        .iter()
        .filter_map(|id| ctx.cache.channel(*id))
        .filter(|channel| matches!(channel.kind, ChannelType::GuildText | ChannelType::GuildAnnouncement))
        .map(|channel| {
            let name = channel.name.clone().unwrap_or_default();
            (
                channel.position.unwrap_or_default(),
                channel.id.get(),
                WelcomeChannel { id: channel.id.to_string(), name },
            )
        })
        .collect();
    channels.sort_by_key(|(position, id, _)| (*position, *id));
    channels.into_iter().map(|(.., channel)| channel).collect()
}

async fn build(ctx: &Ctx, guild_id: Id<GuildMarker>) -> ApiResult<WelcomeSettings> {
    let guild = guild_id.to_string();
    let settings = service::get(&ctx.db, &guild).await?;
    let draft = Draft::from(&settings);
    let post = |what: &str, id: &str, needed| rights::check(ctx, what, id, needed, false);
    let post_problems = accueil::post_problems(&settings, &post).iter().map(|p| p.for_site()).collect();
    let cached = ctx.cache.guild(guild_id);
    let guild_name = cached.as_ref().map(|g| g.name().to_owned()).unwrap_or_default();
    let member_count = cached.as_ref().and_then(|g| g.member_count());
    drop(cached);
    Ok(WelcomeSettings {
        channel_id: draft.channel_id,
        text: draft.text,
        image_url: draft.image_url,
        rules_channel_id: draft.rules_channel_id,
        apply_channel_id: draft.apply_channel_id,
        general_channel_id: draft.general_channel_id,
        leave_channel_id: draft.leave_channel_id,
        leave_enabled: draft.leave_enabled,
        default_text: accueil::DEFAULT_TEXT.to_owned(),
        guild_name,
        member_count,
        channels: text_channels(ctx, guild_id),
        updated_at: service::updated_at(&ctx.db, &guild).await?.map(iso_db),
        post_problems,
    })
}

/// Chaque salon réglé est un salon textuel ou d'annonces du serveur ; l'erreur nomme le champ fautif.
fn check_channels(ctx: &Ctx, guild_id: Id<GuildMarker>, settings: &Settings) -> ApiResult<()> {
    let known = text_channels(ctx, guild_id);
    let chosen = [
        ("Salon de bienvenue", &settings.channel_id),
        ("Salon du règlement", &settings.rules_channel_id),
        ("Salon des candidatures", &settings.apply_channel_id),
        ("Salon de discussion", &settings.general_channel_id),
        ("Salon des départs", &settings.leave_channel_id),
    ];
    for (label, id) in chosen {
        if let Some(id) = id
            && !known.iter().any(|channel| channel.id == *id)
        {
            return Err(ApiError::invalid(format!(
                "{label} introuvable sur ce serveur (supprimé ?) : choisis un salon textuel dans la liste."
            )));
        }
    }
    Ok(())
}

/// Réglages de l'accueil (`accueil.regler`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/config/accueil", tag = "reglages", operation_id = "getWelcomeSettings",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Réglages", body = WelcomeSettings),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn settings(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require(&guild, Perm::AccueilRegler)?;
    Ok(json(&build(&ctx, guild_id).await?))
}

/// Règle les messages de bienvenue et de départ (`accueil.regler`), journalisé.
#[utoipa::path(
    put, path = "/api/guilds/{guild}/config/accueil", tag = "reglages", operation_id = "updateWelcomeSettings",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = WelcomeUpdate,
    responses(
        (status = 200, description = "Réglages à jour", body = WelcomeSettings),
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
    JsonBody(update): JsonBody<WelcomeUpdate>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::AccueilRegler)?;
    let settings = Draft::from(update).check().map_err(ApiError::invalid)?;
    check_channels(&ctx, guild_id, &settings)?;
    let saved = service::save(&ctx.db, &guild_id.to_string(), &settings, DbTime::now()).await?;
    record(&ctx, &session, guild_id, Entry::new(Action::Config, None, accueil::summary(&saved))).await;
    Ok(json(&build(&ctx, guild_id).await?))
}
