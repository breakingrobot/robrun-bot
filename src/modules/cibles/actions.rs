//! Parcours des cibles de raid communs à Discord et au site : repérer une
//! cible, la corriger, changer son statut, voter, la convertir en op, clore au
//! wipe. Chaque parcours renvoie soit le résultat, soit un message d'erreur
//! prêt à montrer ; la vérification des droits et le journal restent à
//! l'appelant (interaction ou requête).

use super::{
    Details, Status, may_edit, pick_cycle, publish,
    service::{self, Cible, NewCible, Voted},
};
use crate::{
    context::Ctx,
    modules::ops::{self, actions::OpForm},
    util::time::DbTime,
};
use anyhow::Result;

pub const NO_CIBLE: &str = "Cette cible n'existe pas (ou plus) sur ce serveur.";
pub const OP_OPEN: &str = "Une op est déjà prévue sur cette cible : clos-la ou annule-la avant d'en lancer une autre.";

/// Repère une cible : enregistre saisie et captures, ouvre sa fiche dans le
/// forum, rafraîchit le panneau. `cycle` : serveur de jeu choisi s'il y en a
/// plusieurs. Renvoie aussi si la fiche a pu être publiée.
pub async fn create(
    ctx: &Ctx,
    guild: &str,
    cycle: Option<&str>,
    details: &Details,
    captures: &[(&str, Vec<u8>)],
    by: &str,
) -> Result<Result<(Cible, bool), String>> {
    let cycles = crate::modules::cycle::service::active(&ctx.db, guild).await?;
    let cycle_id = match pick_cycle(&cycles, cycle) {
        Ok(id) => id,
        Err(message) => return Ok(Err(message)),
    };
    let new = NewCible { guild, cycle_id: &cycle_id, details, captures, by };
    let cible = service::create(&ctx.db, new, DbTime::now()).await?;
    let posted = match publish::post_card(ctx, &cible, captures).await {
        Ok(posted) => posted,
        Err(error) => {
            tracing::warn!(%guild, cible = %cible.id, ?error, "fiche de cible : publication impossible");
            false
        }
    };
    publish::refresh_panel(ctx, guild).await;
    let cible = service::get(&ctx.db, guild, &cible.id).await?.unwrap_or(cible);
    Ok(Ok((cible, posted)))
}

/// Cible ouverte que `by` peut modifier (auteur, ou `cible.gerer`).
async fn editable(ctx: &Ctx, guild: &str, id: &str, by: &str, manager: bool) -> Result<Result<Cible, String>> {
    let Some(cible) = service::get(&ctx.db, guild, id).await? else { return Ok(Err(NO_CIBLE.to_owned())) };
    Ok(may_edit(by, &cible.created_by, manager, !cible.is_open()).map(|()| cible).map_err(str::to_owned))
}

/// Corrige la saisie d'une cible (déjà vérifiée par `parse_form`).
pub async fn update(
    ctx: &Ctx,
    guild: &str,
    id: &str,
    details: &Details,
    by: &str,
    manager: bool,
) -> Result<Result<Cible, String>> {
    if let Err(message) = editable(ctx, guild, id, by, manager).await? {
        return Ok(Err(message));
    }
    let Some(cible) = service::update_details(&ctx.db, guild, id, details, by, DbTime::now()).await? else {
        return Ok(Err(super::CLOSED.to_owned()));
    };
    publish::refresh(ctx, guild, id).await;
    Ok(Ok(cible))
}

/// Change le statut d'une cible. `None` si rien ne change (pas de journal).
pub async fn set_status(
    ctx: &Ctx,
    guild: &str,
    id: &str,
    status: Status,
    by: &str,
    manager: bool,
) -> Result<Result<Option<Cible>, String>> {
    let cible = match editable(ctx, guild, id, by, manager).await? {
        Ok(cible) => cible,
        Err(message) => return Ok(Err(message)),
    };
    if cible.status() == status {
        return Ok(Ok(None));
    }
    let Some(cible) = service::set_status(&ctx.db, guild, id, status, by, DbTime::now()).await? else {
        return Ok(Err(super::CLOSED.to_owned()));
    };
    publish::refresh(ctx, guild, id).await;
    Ok(Ok(Some(cible)))
}

/// Ajoute ou retire l'intérêt de `user` ; `want` : état voulu (site), `None` : bascule (bouton).
/// Renvoie l'intérêt après coup.
pub async fn vote(ctx: &Ctx, guild: &str, id: &str, user: &str, want: Option<bool>) -> Result<Result<bool, String>> {
    if let Some(want) = want {
        let has = service::voters(&ctx.db, guild, id).await?.iter().any(|voter| voter == user);
        if has == want {
            return Ok(match service::get(&ctx.db, guild, id).await? {
                None => Err(NO_CIBLE.to_owned()),
                Some(cible) if !cible.is_open() => Err(super::CLOSED.to_owned()),
                Some(_) => Ok(want),
            });
        }
    }
    let interested = match service::vote(&ctx.db, guild, id, user, DbTime::now()).await? {
        Voted::NoCible => return Ok(Err(NO_CIBLE.to_owned())),
        Voted::Closed => return Ok(Err(super::CLOSED.to_owned())),
        Voted::Added => true,
        Voted::Removed => false,
    };
    publish::refresh(ctx, guild, id).await;
    Ok(Ok(interested))
}

/// Op créée à partir d'une cible.
pub struct Converted {
    pub cible: Cible,
    pub created: ops::actions::Created,
}

/// Convertit une cible ouverte en op de raid (droit `op.creer` vérifié avant) :
/// même création qu'une op ordinaire, sur le serveur de jeu de la cible ; la
/// cible passe « planifiée ». Refusé si une op ouverte en est déjà née.
pub async fn convert(
    ctx: &Ctx,
    guild: &str,
    id: &str,
    (date, time): (Option<&str>, &str),
    by: &str,
) -> Result<Result<Converted, String>> {
    let Some(cible) = service::get(&ctx.db, guild, id).await? else { return Ok(Err(NO_CIBLE.to_owned())) };
    if !cible.is_open() {
        return Ok(Err(super::CLOSED.to_owned()));
    }
    if let Some(op_id) = &cible.op_id
        && ops::service::get(&ctx.db, guild, op_id).await?.is_some_and(|op| op.is_open())
    {
        return Ok(Err(OP_OPEN.to_owned()));
    }
    let form = OpForm {
        kind: Some(ops::Kind::Raid),
        title: Some(super::op_title(&cible.name)),
        date: date.map(str::to_owned),
        time: time.to_owned(),
        size: None,
        cycle: cible.cycle_id.clone(),
    };
    let created = match ops::actions::create(ctx, guild, &form, by).await? {
        Ok(created) => created,
        Err(message) => return Ok(Err(message)),
    };
    let Some(cible) = service::link_op(&ctx.db, guild, id, &created.op.id, by, DbTime::now()).await? else {
        return Ok(Err(super::CLOSED.to_owned()));
    };
    publish::refresh(ctx, guild, id).await;
    Ok(Ok(Converted { cible, created }))
}

/// Clôt les cibles des cycles terminés (wipe) et verrouille leurs fiches.
pub async fn close_wiped(ctx: &Ctx) -> Result<()> {
    let closed = service::close_wiped(&ctx.db, DbTime::now()).await?;
    for cible in &closed {
        publish::refresh(ctx, &cible.guild_id, &cible.id).await;
    }
    Ok(())
}
