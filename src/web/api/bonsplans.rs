//! Bons plans : liste classée, propositions de la personne, file de relecture
//! du staff ; proposer, voter, valider ou refuser, retirer.
//!
//! Mêmes parcours que `/bonplan` (`modules::bonsplans::actions`) : le panneau
//! Discord et le direct suivent pareil ; validation, refus et retrait d'un bon
//! plan validé sont journalisés.

use super::{
    ApiError, ApiResult, JsonBody, MemberRef, Members, Session, clan::record, created, iso_db, json, no_content,
    require_member,
};
use crate::{
    context::{Context, Ctx},
    modules::{
        audit::{Action, Entry},
        bonsplans::{
            Category, Status, Withdrawal,
            actions::{self, Decision, Input, Kind, Refusal},
            may_review, may_vote, may_withdraw,
            service::{self, Filter, Plan},
            views,
        },
        permissions::Perm,
    },
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use twilight_model::id::{Id, marker::GuildMarker};
use utoipa::ToSchema;

/// Catégorie d'un bon plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BonPlanCategory {
    Argent,
    Braquage,
    Base,
    Combat,
    Astuce,
}

impl From<Category> for BonPlanCategory {
    fn from(category: Category) -> Self {
        match category {
            Category::Argent => Self::Argent,
            Category::Braquage => Self::Braquage,
            Category::Base => Self::Base,
            Category::Combat => Self::Combat,
            Category::Astuce => Self::Astuce,
        }
    }
}

impl From<BonPlanCategory> for Category {
    fn from(category: BonPlanCategory) -> Self {
        match category {
            BonPlanCategory::Argent => Self::Argent,
            BonPlanCategory::Braquage => Self::Braquage,
            BonPlanCategory::Base => Self::Base,
            BonPlanCategory::Combat => Self::Combat,
            BonPlanCategory::Astuce => Self::Astuce,
        }
    }
}

/// Statut d'un bon plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BonPlanStatus {
    EnAttente,
    Valide,
    Refuse,
    Retire,
}

impl From<Status> for BonPlanStatus {
    fn from(status: Status) -> Self {
        match status {
            Status::EnAttente => Self::EnAttente,
            Status::Valide => Self::Valide,
            Status::Refuse => Self::Refuse,
            Status::Retire => Self::Retire,
        }
    }
}

/// Une catégorie avec son libellé.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BonPlanCategoryInfo {
    pub code: BonPlanCategory,
    pub label: String,
    pub emoji: String,
}

/// Un bon plan, tel que la personne connectée le voit.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BonPlanView {
    pub id: String,
    pub title: String,
    pub body: String,
    pub category: BonPlanCategory,
    /// Illustration ou source (https).
    #[schema(required = true)]
    pub link: Option<String>,
    pub status: BonPlanStatus,
    pub author: MemberRef,
    pub created_at: String,
    /// Dernière décision du staff.
    #[schema(required = true)]
    pub reviewed_by: Option<MemberRef>,
    #[schema(required = true)]
    pub reviewed_at: Option<String>,
    /// Motif d'un refus.
    #[schema(required = true)]
    pub review_note: Option<String>,
    pub votes: i64,
    /// La personne connectée a voté 👍.
    pub voted: bool,
    /// La personne connectée en est l'auteur.
    pub mine: bool,
    /// Peut voter : du clan, bon plan validé, pas le sien.
    pub can_vote: bool,
    /// Peut valider ou refuser : `bonplan.valider`, du clan, en attente, pas le sien.
    pub can_review: bool,
    /// Peut retirer : l'auteur (en attente) ou `bonplan.valider` (validé), du clan.
    pub can_withdraw: bool,
}

/// Page des bons plans.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BonPlanBoard {
    /// Bons plans validés, les plus utiles d'abord.
    pub plans: Vec<BonPlanView>,
    /// Propositions de la personne connectée, tous statuts.
    pub mine: Vec<BonPlanView>,
    /// Propositions à relire, la plus ancienne d'abord (vide sans `bonplan.valider`).
    pub pending: Vec<BonPlanView>,
    pub categories: Vec<BonPlanCategoryInfo>,
    /// `bonplan.valider`.
    pub can_manage: bool,
    /// Du clan : seul un membre propose ou vote (un admin hors du clan regarde).
    pub can_propose: bool,
}

/// Ce qu'il faut pour dessiner les bons plans d'un serveur.
struct Viewer<'a> {
    members: Members<'a>,
    me: String,
    manager: bool,
    member: bool,
    voted: HashSet<String>,
}

impl<'a> Viewer<'a> {
    async fn new(ctx: &'a Ctx, session: &Session, guild_id: Id<GuildMarker>) -> ApiResult<Self> {
        let me = session.viewer.id.to_string();
        Ok(Self {
            members: Members::new(ctx, guild_id),
            voted: service::voted_by(&ctx.db, &guild_id.to_string(), &me).await?,
            manager: session.can(guild_id, Perm::BonPlanValider),
            member: crate::modules::permissions::in_group(ctx, guild_id, session.viewer.id).await?,
            me,
        })
    }

    fn plan(&self, plan: &Plan) -> BonPlanView {
        let status = plan.status();
        BonPlanView {
            id: plan.id.clone(),
            title: plan.title.clone(),
            body: plan.body.clone(),
            category: plan.category().into(),
            link: plan.link.clone(),
            status: status.into(),
            author: self.members.get(&plan.author),
            created_at: iso_db(plan.created_at),
            reviewed_by: plan.reviewed_by.as_deref().map(|user| self.members.get(user)),
            reviewed_at: plan.reviewed_at.map(iso_db),
            review_note: plan.review_note.clone(),
            votes: plan.votes,
            voted: self.voted.contains(&plan.id),
            mine: plan.author == self.me,
            can_vote: self.member && may_vote(&self.me, &plan.author, status).is_ok(),
            can_review: self.member && self.manager && may_review(&self.me, &plan.author, status).is_ok(),
            can_withdraw: self.member && may_withdraw(&self.me, &plan.author, status, self.manager).is_ok(),
        }
    }

    fn plans(&self, plans: &[Plan]) -> Vec<BonPlanView> {
        plans.iter().map(|plan| self.plan(plan)).collect()
    }
}

fn refusal(refusal: Refusal) -> ApiError {
    match refusal.kind {
        Kind::Invalid => ApiError::invalid(refusal.message),
        Kind::NotFound => ApiError::not_found(refusal.message),
        Kind::Forbidden => ApiError::forbidden(refusal.message),
        Kind::Conflict => ApiError::new(StatusCode::CONFLICT, refusal.message),
    }
}

/// Bons plans validés, propositions de la personne et file de relecture (`bonplan.proposer`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/bons-plans", tag = "bonsplans", operation_id = "getBonsPlans",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Page des bons plans", body = BonPlanBoard),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn show(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require(&guild, Perm::BonPlanProposer)?;
    let gid = guild_id.to_string();
    let viewer = Viewer::new(&ctx, &session, guild_id).await?;
    let validated = service::list(&ctx.db, &gid, &Filter { status: Some(Status::Valide), ..Filter::default() }).await?;
    let mine = service::list(&ctx.db, &gid, &Filter { author: Some(&viewer.me), ..Filter::default() }).await?;
    let pending = if viewer.manager {
        service::list(&ctx.db, &gid, &Filter { status: Some(Status::EnAttente), ..Filter::default() }).await?
    } else {
        Vec::new()
    };
    Ok(json(&BonPlanBoard {
        plans: viewer.plans(&validated),
        mine: viewer.plans(&mine),
        pending: viewer.plans(&pending),
        categories: Category::ALL
            .iter()
            .map(|c| BonPlanCategoryInfo {
                code: (*c).into(),
                label: c.label().to_owned(),
                emoji: c.emoji().to_owned(),
            })
            .collect(),
        can_manage: viewer.manager,
        can_propose: viewer.member,
    }))
}

/// Proposition d'un bon plan.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BonPlanCreate {
    /// 3 à 80 caractères.
    pub title: String,
    /// 10 à 1000 caractères.
    pub body: String,
    pub category: BonPlanCategory,
    /// Lien https, 300 caractères au plus.
    pub link: Option<String>,
}

/// Propose un bon plan : il attend la relecture du staff (`bonplan.proposer`, membre du clan).
#[utoipa::path(
    post, path = "/api/guilds/{guild}/bons-plans", tag = "bonsplans", operation_id = "proposeBonPlan",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = BonPlanCreate,
    responses(
        (status = 201, description = "Proposition enregistrée", body = BonPlanView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 409, description = "Trop de propositions en attente", body = super::ErrorBody),
        (status = 422, description = "Saisie invalide, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn propose(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(body): JsonBody<BonPlanCreate>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::BonPlanProposer)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let me = session.viewer.id.to_string();
    let category = Category::from(body.category).code();
    let input = Input { title: &body.title, body: &body.body, category, link: body.link.as_deref() };
    let plan = actions::propose(&ctx, &guild_id.to_string(), input, &me).await?.map_err(refusal)?;
    Ok(created(&Viewer::new(&ctx, &session, guild_id).await?.plan(&plan)))
}

/// Décision du staff.
#[derive(Clone, Copy, Debug, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BonPlanVerdict {
    Valider,
    Refuser,
}

/// Validation ou refus d'une proposition.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BonPlanDecision {
    pub verdict: BonPlanVerdict,
    /// Motif d'un refus, 200 caractères au plus.
    pub reason: Option<String>,
}

/// Valide ou refuse une proposition en attente (`bonplan.valider`, pas la sienne). Journalisé.
#[utoipa::path(
    post, path = "/api/guilds/{guild}/bons-plans/{plan}/decision", tag = "bonsplans",
    operation_id = "reviewBonPlan",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("plan" = String, Path, description = "Identifiant du bon plan"),
    ),
    request_body = BonPlanDecision,
    responses(
        (status = 200, description = "Bon plan à jour", body = BonPlanView),
        (status = 403, description = "Droit insuffisant, ou sa propre proposition", body = super::ErrorBody),
        (status = 404, description = "Bon plan introuvable", body = super::ErrorBody),
        (status = 409, description = "Plus en attente", body = super::ErrorBody),
        (status = 422, description = "Motif trop long, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn review(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, plan)): Path<(String, String)>,
    JsonBody(body): JsonBody<BonPlanDecision>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::BonPlanValider)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let me = session.viewer.id.to_string();
    let (decision, action) = match body.verdict {
        BonPlanVerdict::Valider => (Decision::Validate, Action::BonPlanValide),
        BonPlanVerdict::Refuser => (Decision::Refuse(body.reason.as_deref()), Action::BonPlanRefuse),
    };
    let plan = actions::review(&ctx, &guild_id.to_string(), &plan, decision, &me).await?.map_err(refusal)?;
    record(&ctx, &session, guild_id, Entry::new(action, None, views::journal(&plan))).await;
    Ok(json(&Viewer::new(&ctx, &session, guild_id).await?.plan(&plan)))
}

/// Vote 👍 pour un bon plan validé, ou retire son vote (`bonplan.proposer`, membre du clan).
#[utoipa::path(
    put, path = "/api/guilds/{guild}/bons-plans/{plan}/vote", tag = "bonsplans", operation_id = "voteBonPlan",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("plan" = String, Path, description = "Identifiant du bon plan"),
    ),
    responses(
        (status = 200, description = "Bon plan à jour", body = BonPlanView),
        (status = 403, description = "Droit insuffisant, ou son propre bon plan", body = super::ErrorBody),
        (status = 404, description = "Bon plan introuvable", body = super::ErrorBody),
        (status = 409, description = "Bon plan pas validé", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn vote(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, plan)): Path<(String, String)>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::BonPlanProposer)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let me = session.viewer.id.to_string();
    let (plan, _) = actions::vote(&ctx, &guild_id.to_string(), &plan, &me).await?.map_err(refusal)?;
    Ok(json(&Viewer::new(&ctx, &session, guild_id).await?.plan(&plan)))
}

/// Retire un bon plan : l'auteur sa proposition en attente (supprimée), `bonplan.valider` un bon plan validé
/// (journalisé).
#[utoipa::path(
    delete, path = "/api/guilds/{guild}/bons-plans/{plan}", tag = "bonsplans", operation_id = "withdrawBonPlan",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("plan" = String, Path, description = "Identifiant du bon plan"),
    ),
    responses(
        (status = 204, description = "Bon plan retiré"),
        (status = 403, description = "Ni l'auteur d'une proposition en attente, ni le staff", body = super::ErrorBody),
        (status = 404, description = "Bon plan introuvable", body = super::ErrorBody),
        (status = 409, description = "Déjà refusé ou retiré", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn withdraw(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, plan)): Path<(String, String)>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::BonPlanProposer)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let me = session.viewer.id.to_string();
    let manager = session.can(guild_id, Perm::BonPlanValider);
    let (plan, withdrawal) =
        actions::withdraw(&ctx, &guild_id.to_string(), &plan, &me, manager).await?.map_err(refusal)?;
    if withdrawal == Withdrawal::Retire {
        record(&ctx, &session, guild_id, Entry::new(Action::BonPlanRetire, None, views::journal(&plan))).await;
    }
    Ok(no_content())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_keep_their_meaning_between_the_api_and_the_bot() {
        for category in Category::ALL {
            assert_eq!(Category::from(BonPlanCategory::from(category)), category);
            assert_eq!(serde_json::to_value(BonPlanCategory::from(category)).unwrap(), category.code());
        }
        assert_eq!(serde_json::to_value(BonPlanStatus::EnAttente).unwrap(), "en_attente");
    }
}
