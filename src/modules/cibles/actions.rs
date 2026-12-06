//! Parcours des cibles de raid communs à Discord et au site : repérer une
//! cible, la corriger, changer son statut, voter, la convertir en op, clore au
//! wipe. Chaque parcours renvoie soit le résultat, soit un message d'erreur
//! prêt à montrer ; la vérification des droits et le journal restent à
//! l'appelant (interaction ou requête).

use super::{
    Details, Posted, Status, may_edit, may_spot, pick_cycle, publish,
    service::{self, Cible, Claim, NewCible, Voted},
};
use crate::{
    context::Ctx,
    modules::{
        ops::{self, actions::OpForm},
        raid::districts,
    },
    util::time::DbTime,
};
use anyhow::Result;

pub const NO_CIBLE: &str = "Cette cible n'existe pas (ou plus) sur ce serveur.";
pub const OP_OPEN: &str = "Une op est déjà prévue sur cette cible : clos-la ou annule-la avant d'en lancer une autre.";
pub const CONVERTING: &str = "Cette cible est déjà en train d'être lancée en op : regarde les ops dans un instant.";

/// Anti-abus : refus si `by` a déjà repéré trop de cibles depuis une heure.
/// À appeler avant de télécharger les captures, et revérifié à la création.
pub async fn spot_refusal(ctx: &Ctx, guild: &str, by: &str) -> Result<Option<String>> {
    let since = DbTime(DbTime::now().0 - jiff::SignedDuration::from_hours(1));
    Ok(may_spot(service::spotted_since(&ctx.db, guild, by, since).await?).err())
}

/// Repère une cible : enregistre saisie et captures, ouvre sa fiche dans le
/// forum, rafraîchit le panneau. `cycle` : serveur de jeu choisi s'il y en a
/// plusieurs. Renvoie aussi le sort de la fiche.
pub async fn create(
    ctx: &Ctx,
    guild: &str,
    cycle: Option<&str>,
    details: &Details,
    captures: &[(&str, Vec<u8>)],
    by: &str,
) -> Result<Result<(Cible, Posted), String>> {
    // Un seul repérage à la fois : sinon des commandes lancées ensemble passeraient
    // toutes le contrôle avant qu'aucune cible ne soit enregistrée.
    static SPOTTING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _one_at_a_time = SPOTTING.lock().await;
    if let Some(refusal) = spot_refusal(ctx, guild, by).await? {
        return Ok(Err(refusal));
    }
    let cycles = crate::modules::cycle::service::active(&ctx.db, guild).await?;
    let cycle_id = match pick_cycle(&cycles, cycle) {
        Ok(id) => id,
        Err(message) => return Ok(Err(message)),
    };
    let now = DbTime::now();
    let Some(input) = &details.district else { return Ok(Err(districts::missing())) };
    let district = match districts::service::resolve(&ctx.db, guild, input, by, now).await? {
        Ok(district) => district,
        Err(message) => return Ok(Err(message)),
    };
    let new = NewCible { guild, cycle_id: &cycle_id, details, district: &district, captures, by };
    let cible = service::create(&ctx.db, new, now).await?;
    let posted = publish::post_card(ctx, &cible, captures).await?;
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
    let before = match editable(ctx, guild, id, by, manager).await? {
        Ok(cible) => cible,
        Err(message) => return Ok(Err(message)),
    };
    let now = DbTime::now();
    let district = match &details.district {
        Some(input) => match districts::service::resolve(&ctx.db, guild, input, by, now).await? {
            Ok(district) => Some(district),
            Err(message) => return Ok(Err(message)),
        },
        None => None,
    };
    let Some(cible) = service::update_details(&ctx.db, guild, id, (details, district.as_ref()), by, now).await? else {
        // Close entre-temps : un district tout juste ajouté pour elle ne reste pas.
        if let Some(district) = &district {
            districts::service::prune(&ctx.db, guild, &district.id).await?;
        }
        return Ok(Err(super::CLOSED.to_owned()));
    };
    // La cible quitte un district : il disparaît si plus rien ne s'en sert.
    if let Some(left) = before.district_id.filter(|left| cible.district_id.as_ref() != Some(left)) {
        districts::service::prune(&ctx.db, guild, &left).await?;
    }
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
    // Réservée avant de créer l'op : de deux conversions simultanées, une seule crée une op.
    match service::claim_op(&ctx.db, guild, id, DbTime::now()).await? {
        Claim::Claimed => {}
        Claim::NoCible => return Ok(Err(NO_CIBLE.to_owned())),
        Claim::Closed => return Ok(Err(super::CLOSED.to_owned())),
        Claim::OpOpen => return Ok(Err(OP_OPEN.to_owned())),
        Claim::Busy => return Ok(Err(CONVERTING.to_owned())),
    }
    let converted = convert_claimed(ctx, guild, id, (date, time), by).await;
    if !matches!(converted, Ok(Ok(_))) {
        service::release_op(&ctx.db, guild, id).await?;
    }
    converted
}

async fn convert_claimed(
    ctx: &Ctx,
    guild: &str,
    id: &str,
    (date, time): (Option<&str>, &str),
    by: &str,
) -> Result<Result<Converted, String>> {
    let Some(cible) = service::get(&ctx.db, guild, id).await? else { return Ok(Err(NO_CIBLE.to_owned())) };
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
    for (guild, ids) in by_guild(&closed) {
        publish::refresh_many(ctx, guild, &ids).await;
    }
    Ok(())
}

/// Cibles regroupées par serveur : un panneau à rafraîchir par serveur, pas un par cible.
fn by_guild(cibles: &[Cible]) -> std::collections::BTreeMap<&str, Vec<String>> {
    let mut grouped: std::collections::BTreeMap<&str, Vec<String>> = std::collections::BTreeMap::new();
    for cible in cibles {
        grouped.entry(&cible.guild_id).or_default().push(cible.id.clone());
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wiped_targets_refresh_one_panel_per_server() {
        let mut elsewhere = Cible::sample("c3", "Tour", Status::Reperee, true);
        elsewhere.guild_id = "g2".to_owned();
        let closed = [
            Cible::sample("c1", "Entrepôt", Status::Reperee, true),
            elsewhere,
            Cible::sample("c2", "Silo", Status::Raidee, true),
        ];
        let grouped: Vec<(&str, Vec<String>)> = by_guild(&closed).into_iter().collect();
        assert_eq!(grouped, [("g1", vec!["c1".to_owned(), "c2".to_owned()]), ("g2", vec!["c3".to_owned()])]);
    }
}
