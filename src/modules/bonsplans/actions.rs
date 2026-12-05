//! Parcours des bons plans communs à Discord et au site : proposer, valider ou
//! refuser, retirer, voter. Chaque parcours renvoie soit le résultat, soit un
//! refus prêt à montrer ; la vérification des droits (`bonplan.*`, garde
//! membre) et le journal restent à l'appelant (interaction ou requête).

use super::{
    Status, Withdrawal, may_propose, may_review, may_see, may_vote, may_withdraw, parse_draft, parse_reason, publish,
    service::{self, Plan},
};
use crate::{context::Ctx, discord::messages::parse_id, util::time::DbTime};
use anyhow::Result;
use sqlx::SqlitePool;

pub const NOT_FOUND: &str = "Ce bon plan n'existe pas (ou plus) sur ce serveur.";
pub const AUTHOR_GONE: &str = "L'auteur n'est plus du clan : rien n'est publié en son nom. Refuse la proposition.";
const CHANGED: &str = "Ce bon plan vient de changer : rouvre-le pour voir où il en est.";

/// Nature d'un refus : le site en tire le code HTTP.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Saisie invalide.
    Invalid,
    /// Bon plan inconnu, ou invisible pour la personne.
    NotFound,
    /// Pas à cette personne de le faire.
    Forbidden,
    /// L'état du bon plan ne le permet pas (ou plus).
    Conflict,
}

/// Refus prêt à montrer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub kind: Kind,
    pub message: String,
}

impl Refusal {
    fn new(kind: Kind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into() }
    }
}

pub type Outcome<T> = Result<Result<T, Refusal>>;

/// Saisie d'une proposition.
#[derive(Clone, Copy, Debug)]
pub struct Input<'a> {
    pub title: &'a str,
    pub body: &'a str,
    pub category: &'a str,
    pub link: Option<&'a str>,
}

/// Décision du staff sur une proposition.
#[derive(Clone, Copy, Debug)]
pub enum Decision<'a> {
    Validate,
    Refuse(Option<&'a str>),
}

/// Bon plan visible de `me` : validé, ou le sien, ou `bonplan.valider`.
pub async fn find(db: &SqlitePool, guild: &str, id: &str, me: &str, manager: bool) -> Outcome<Plan> {
    Ok(match service::get(db, guild, id.trim()).await? {
        Some(plan) if may_see(me, &plan.author, plan.status(), manager) => Ok(plan),
        _ => Err(Refusal::new(Kind::NotFound, NOT_FOUND)),
    })
}

/// Propose un bon plan : il attend la relecture du staff.
pub async fn propose(ctx: &Ctx, guild: &str, input: Input<'_>, by: &str) -> Outcome<Plan> {
    let draft = match parse_draft(input.title, input.body, input.category, input.link) {
        Ok(draft) => draft,
        Err(message) => return Ok(Err(Refusal::new(Kind::Invalid, message))),
    };
    if let Err(message) = may_propose(service::pending_count(&ctx.db, guild, by).await?) {
        return Ok(Err(Refusal::new(Kind::Conflict, message)));
    }
    let plan = service::create(&ctx.db, guild, &draft, by, DbTime::now()).await?;
    publish::refresh(ctx, guild).await;
    Ok(Ok(plan))
}

/// Valide ou refuse une proposition en attente (`bonplan.valider`, pas la sienne).
pub async fn review(ctx: &Ctx, guild: &str, id: &str, decision: Decision<'_>, by: &str) -> Outcome<Plan> {
    let plan = match find(&ctx.db, guild, id, by, true).await? {
        Ok(plan) => plan,
        Err(refusal) => return Ok(Err(refusal)),
    };
    if let Err(message) = may_review(by, &plan.author, plan.status()) {
        let kind = if plan.status() == Status::EnAttente { Kind::Forbidden } else { Kind::Conflict };
        return Ok(Err(Refusal::new(kind, message)));
    }
    if matches!(decision, Decision::Validate) && !author_in_clan(ctx, guild, &plan.author).await? {
        return Ok(Err(Refusal::new(Kind::Conflict, AUTHOR_GONE)));
    }
    let (to, note) = match decision {
        Decision::Validate => (Status::Valide, None),
        Decision::Refuse(reason) => match parse_reason(reason) {
            Ok(note) => (Status::Refuse, note),
            Err(message) => return Ok(Err(Refusal::new(Kind::Invalid, message))),
        },
    };
    let decided =
        service::decide(&ctx.db, guild, &plan.id, (Status::EnAttente, to), by, note.as_deref(), DbTime::now()).await?;
    if !decided {
        return Ok(Err(Refusal::new(Kind::Conflict, CHANGED)));
    }
    publish::refresh(ctx, guild).await;
    reload(&ctx.db, guild, &plan.id).await
}

/// Retire un bon plan : l'auteur sa proposition en attente (supprimée), le
/// staff un bon plan validé (marqué retiré). Renvoie le bon plan tel qu'avant
/// une suppression, tel qu'après un retrait.
pub async fn withdraw(ctx: &Ctx, guild: &str, id: &str, by: &str, manager: bool) -> Outcome<(Plan, Withdrawal)> {
    let plan = match find(&ctx.db, guild, id, by, manager).await? {
        Ok(plan) => plan,
        Err(refusal) => return Ok(Err(refusal)),
    };
    let withdrawal = match may_withdraw(by, &plan.author, plan.status(), manager) {
        Ok(withdrawal) => withdrawal,
        Err(message) => {
            let kind = if plan.status() == Status::Refuse || plan.status() == Status::Retire {
                Kind::Conflict
            } else {
                Kind::Forbidden
            };
            return Ok(Err(Refusal::new(kind, message)));
        }
    };
    let done = match withdrawal {
        Withdrawal::Delete => service::delete_pending(&ctx.db, guild, &plan.id, by).await?,
        Withdrawal::Retire => {
            let step = (Status::Valide, Status::Retire);
            service::decide(&ctx.db, guild, &plan.id, step, by, None, DbTime::now()).await?
        }
    };
    if !done {
        return Ok(Err(Refusal::new(Kind::Conflict, CHANGED)));
    }
    publish::refresh(ctx, guild).await;
    let plan = match withdrawal {
        Withdrawal::Delete => plan,
        Withdrawal::Retire => match reload(&ctx.db, guild, &plan.id).await? {
            Ok(plan) => plan,
            Err(refusal) => return Ok(Err(refusal)),
        },
    };
    Ok(Ok((plan, withdrawal)))
}

/// Vote « utile », ou retire son vote. Renvoie le bon plan à jour et si la personne vote désormais.
pub async fn vote(ctx: &Ctx, guild: &str, id: &str, by: &str) -> Outcome<(Plan, bool)> {
    let plan = match find(&ctx.db, guild, id, by, false).await? {
        Ok(plan) => plan,
        Err(refusal) => return Ok(Err(refusal)),
    };
    if let Err(message) = may_vote(by, &plan.author, plan.status()) {
        let kind = if by == plan.author { Kind::Forbidden } else { Kind::Conflict };
        return Ok(Err(Refusal::new(kind, message)));
    }
    let voted = service::toggle_vote(&ctx.db, guild, &plan.id, by, DbTime::now()).await?;
    publish::refresh(ctx, guild).await;
    Ok(reload(&ctx.db, guild, &plan.id).await?.map(|plan| (plan, voted)))
}

/// L'auteur porte encore un rang du clan (rien n'est publié au nom d'un ancien membre).
async fn author_in_clan(ctx: &Ctx, guild: &str, author: &str) -> Result<bool> {
    match (parse_id(guild), parse_id(author)) {
        (Some(guild_id), Some(user_id)) => crate::modules::permissions::in_group(ctx, guild_id, user_id).await,
        _ => Ok(false),
    }
}

async fn reload(db: &SqlitePool, guild: &str, id: &str) -> Outcome<Plan> {
    Ok(service::get(db, guild, id).await?.ok_or_else(|| Refusal::new(Kind::NotFound, NOT_FOUND)))
}
