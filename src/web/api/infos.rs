//! Panneaux d'information (règlement, aide, recrutement) : textes, salons,
//! rôle d'acceptation et acceptations du règlement, réservés à `infos.regler`
//! (admins par défaut). Chaque enregistrement est journalisé et met à jour le
//! panneau sur Discord, comme le formulaire `/infos modifier` ; un panneau que
//! le bot ne peut pas publier est signalé (`publishProblem`), le texte restant
//! enregistré.

use super::{
    ApiError, ApiResult, JsonBody, MemberRef, Members, RoleRef, Session,
    clan::{record, require_rank},
    iso_db, json, role_ref,
};
use crate::{
    context::{Context, Ctx},
    modules::{
        audit::{Action, Entry},
        infos::{Draft, Kind, publish, service, views},
        permissions::Perm,
    },
    util::time::DbTime,
};
use axum::{
    Router,
    extract::{Path, State},
    routing::{get, put},
};
use serde::{Deserialize, Serialize};
use twilight_model::id::{Id, marker::GuildMarker};
use utoipa::ToSchema;

/// Acceptations récentes renvoyées au site.
const RECENT: i64 = 50;

pub fn routes() -> Router<Context> {
    Router::new().route("/guilds/{guild}/infos", get(show)).route("/guilds/{guild}/infos/{kind}", put(update))
}

/// Panneau d'information.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum InfoKind {
    Reglement,
    Aide,
    Recrutement,
}

impl From<Kind> for InfoKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Reglement => Self::Reglement,
            Kind::Aide => Self::Aide,
            Kind::Recrutement => Self::Recrutement,
        }
    }
}

/// Un panneau : textes saisis (vide : texte par défaut), textes par défaut, salon.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InfoPanel {
    pub kind: InfoKind,
    pub label: String,
    /// Salon du panneau (`/config infos`) ; `null` : pas publié.
    #[schema(required = true)]
    pub channel_id: Option<String>,
    #[schema(required = true)]
    pub channel_name: Option<String>,
    pub title: String,
    pub body: String,
    pub image_url: String,
    /// Pied de page (règlement seulement).
    pub footer: String,
    /// Recrutement ouvert (toujours vrai pour les autres panneaux).
    pub open: bool,
    pub default_title: String,
    pub default_body: String,
    #[schema(required = true)]
    pub default_footer: Option<String>,
    #[schema(required = true)]
    pub updated_at: Option<String>,
    #[schema(required = true)]
    pub updated_by: Option<MemberRef>,
    /// Un message du panneau existe sur Discord (un problème le laisse en place, pas à jour).
    pub published: bool,
    /// Ce qui empêche le bot de publier ou de tenir à jour le panneau dans son
    /// salon (droit manquant, refus de Discord) ; `null` : rien à signaler.
    #[schema(required = true)]
    pub publish_problem: Option<String>,
}

/// Une acceptation du règlement.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InfoAcceptance {
    pub member: MemberRef,
    pub accepted_at: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InfoAcceptances {
    pub total: i64,
    /// Les plus récentes d'abord (50 au plus).
    pub recent: Vec<InfoAcceptance>,
}

/// Les trois panneaux et l'état du règlement.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InfoPanels {
    pub panels: Vec<InfoPanel>,
    /// Rôle posé par « J'accepte » ; `null` : aucun rôle posé.
    #[schema(required = true)]
    pub accept_role: Option<RoleRef>,
    pub acceptances: InfoAcceptances,
    /// Module ticket configuré : un message privé au bot ouvre un ticket.
    pub tickets_enabled: bool,
}

/// Nouveaux textes d'un panneau : remplacent les précédents (champ vide : texte par défaut).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InfoPanelUpdate {
    pub title: String,
    pub body: String,
    pub image_url: String,
    /// Ignoré hors du règlement.
    pub footer: String,
    /// Ignoré hors du recrutement.
    pub open: bool,
}

impl InfoPanelUpdate {
    fn draft(self, kind: Kind) -> Draft {
        Draft {
            title: self.title,
            body: self.body,
            image_url: self.image_url,
            footer: if kind == Kind::Reglement { self.footer } else { String::new() },
            open: kind != Kind::Recrutement || self.open,
        }
    }
}

async fn build(ctx: &Ctx, guild_id: Id<GuildMarker>) -> ApiResult<InfoPanels> {
    let guild = guild_id.to_string();
    let members = Members::new(ctx, guild_id);
    let channel_name =
        |id: &str| id.parse().ok().and_then(|id| ctx.cache.channel(id)).and_then(|channel| channel.name.clone());
    let panels = service::all(&ctx.db, &guild)
        .await?
        .into_iter()
        .map(|panel| InfoPanel {
            publish_problem: publish::problem(ctx, &panel).map(|problem| problem.for_site()),
            published: panel.message_id.is_some(),
            kind: panel.kind.into(),
            label: panel.kind.label().to_owned(),
            channel_name: panel.channel_id.as_deref().and_then(channel_name),
            channel_id: panel.channel_id,
            title: panel.title.unwrap_or_default(),
            body: panel.body.unwrap_or_default(),
            image_url: panel.image_url.unwrap_or_default(),
            footer: panel.footer.unwrap_or_default(),
            open: panel.open,
            default_title: panel.kind.default_title().to_owned(),
            default_body: panel.kind.default_body().to_owned(),
            default_footer: panel.kind.default_footer().map(str::to_owned),
            updated_at: panel.updated_by.as_ref().and(panel.updated_at).map(iso_db),
            updated_by: panel.updated_by.as_deref().map(|id| members.get(id)),
        })
        .collect();
    let (total, recent) = service::acceptances(&ctx.db, &guild, RECENT).await?;
    let recent = recent
        .into_iter()
        .map(|a| InfoAcceptance { member: members.get(&a.user_id), accepted_at: iso_db(a.accepted_at) })
        .collect();
    Ok(InfoPanels {
        panels,
        accept_role: service::accept_role(&ctx.db, &guild).await?.map(|id| role_ref(ctx, &id)),
        acceptances: InfoAcceptances { total, recent },
        tickets_enabled: ctx.modmail.is_some(),
    })
}

/// Panneaux d'information et acceptations du règlement (`infos.regler`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/infos", tag = "infos", operation_id = "getInfoPanels",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Panneaux", body = InfoPanels),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn show(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require(&guild, Perm::InfosRegler)?;
    Ok(json(&build(&ctx, guild_id).await?))
}

/// Remplace les textes d'un panneau (`infos.regler`, membre du clan), journalisé ; le panneau suit sur Discord
/// (sinon, `publishProblem` dit pourquoi).
#[utoipa::path(
    put, path = "/api/guilds/{guild}/infos/{kind}", tag = "infos", operation_id = "updateInfoPanel",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("kind" = InfoKind, Path, description = "Panneau"),
    ),
    request_body = InfoPanelUpdate,
    responses(
        (status = 200, description = "Panneaux à jour", body = InfoPanels),
        (status = 400, description = "Requête invalide", body = super::ErrorBody),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Panneau inconnu", body = super::ErrorBody),
        (status = 422, description = "Saisie refusée", body = super::ErrorBody),
    )
)]
pub async fn update(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, kind)): Path<(String, String)>,
    JsonBody(update): JsonBody<InfoPanelUpdate>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::InfosRegler)?;
    let kind = Kind::from_code(&kind)
        .ok_or_else(|| ApiError::not_found("Panneau inconnu : reglement, aide ou recrutement."))?;
    require_rank(&session, guild_id)?;
    let texts = update.draft(kind).check().map_err(ApiError::invalid)?.without_defaults(kind);
    let by = session.viewer.id.to_string();
    service::save_texts(&ctx.db, &guild_id.to_string(), kind, &texts, &by, DbTime::now()).await?;
    record(&ctx, &session, guild_id, Entry::new(Action::InfosTextes, None, views::journal(kind, &texts))).await;
    // Le panneau modifié seulement, attendu : un refus de Discord revient dans la réponse.
    let refused = publish::refresh_panel(&ctx, &guild_id.to_string(), kind).await;
    let mut panels = build(&ctx, guild_id).await?;
    if let (Some(refused), Some(panel)) = (refused, panels.panels.iter_mut().find(|p| p.kind == InfoKind::from(kind))) {
        panel.publish_problem = Some(refused.for_site());
    }
    Ok(json(&panels))
}
