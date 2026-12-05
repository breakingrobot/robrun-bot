//! Parcours des minuteurs communs à Discord et au site : lancer, arrêter,
//! relancer, mémoriser ses améliorations, changer une durée de référence.
//! Chaque parcours renvoie soit le résultat, soit un message d'erreur prêt à
//! montrer ; la vérification des droits et le journal restent à l'appelant
//! (interaction ou requête). Le tableau du clan et le site suivent.

use super::{
    Kind, Setting, Upgrades, custom_duration, duration, may_start, parse_name, publish,
    service::{self, NewTimer, Timer},
    unique_name,
};
use crate::{context::Ctx, events::Topic, util::time::DbTime};
use anyhow::Result;

pub const NO_TIMER: &str = "Ce minuteur n'existe pas (ou plus), ou il n'est pas à toi.";

/// Lance un minuteur : durée calculée (améliorations, réglages) ou saisie, nom libre.
pub async fn start(
    ctx: &Ctx,
    guild: &str,
    user: &str,
    kind: Kind,
    name: Option<&str>,
    minutes: Option<i64>,
) -> Result<Result<Timer, String>> {
    let name = match parse_name(name, kind) {
        Ok(name) => name,
        Err(message) => return Ok(Err(message)),
    };
    let (span, custom) = match minutes {
        Some(minutes) => match custom_duration(minutes) {
            Ok(span) => (span, true),
            Err(message) => return Ok(Err(message)),
        },
        None => {
            let upgrades = service::upgrades(&ctx.db, guild, user).await?;
            (duration(kind, &upgrades, &service::durations(&ctx.db, guild).await?), false)
        }
    };
    let running: Vec<String> =
        service::mine(&ctx.db, guild, user).await?.into_iter().filter(Timer::is_running).map(|t| t.name).collect();
    if let Err(message) = may_start(running.len()) {
        return Ok(Err(message));
    }
    let timer = NewTimer { kind, name: unique_name(&name, &running), duration: span, custom };
    let timer = service::insert(&ctx.db, guild, user, &timer, DbTime::now()).await?;
    publish::refresh_panel(ctx, guild).await;
    Ok(Ok(timer))
}

/// Arrête un minuteur de la personne (en cours ou terminé) : il disparaît.
pub async fn stop(ctx: &Ctx, guild: &str, user: &str, id: &str) -> Result<Result<Timer, String>> {
    let Some(timer) = service::delete(&ctx.db, guild, user, id.trim()).await? else {
        return Ok(Err(NO_TIMER.to_owned()));
    };
    publish::refresh_panel(ctx, guild).await;
    Ok(Ok(timer))
}

/// Relance un minuteur de la personne à partir de maintenant : même durée s'il
/// a été saisi à la main, sinon recalculée (améliorations et réglages du moment).
pub async fn relaunch(ctx: &Ctx, guild: &str, user: &str, id: &str) -> Result<Result<Timer, String>> {
    let id = id.trim();
    let Some(timer) = service::get(&ctx.db, guild, id).await?.filter(|t| t.user_id == user) else {
        return Ok(Err(NO_TIMER.to_owned()));
    };
    // Un minuteur terminé qui repart reprend un nom libre parmi ceux en cours (« Culture 2 »).
    let mut name = None;
    if !timer.is_running() {
        let running: Vec<String> =
            service::mine(&ctx.db, guild, user).await?.into_iter().filter(Timer::is_running).map(|t| t.name).collect();
        if let Err(message) = may_start(running.len()) {
            return Ok(Err(message));
        }
        name = Some(unique_name(&timer.name, &running)).filter(|free| *free != timer.name);
    }
    let span = if timer.custom {
        timer.duration()
    } else {
        let upgrades = service::upgrades(&ctx.db, guild, user).await?;
        duration(timer.kind(), &upgrades, &service::durations(&ctx.db, guild).await?)
    };
    let Some(timer) = service::restart_as(&ctx.db, guild, user, id, name.as_deref(), span, DbTime::now()).await? else {
        return Ok(Err(NO_TIMER.to_owned()));
    };
    publish::refresh_panel(ctx, guild).await;
    Ok(Ok(timer))
}

/// Mémorise les améliorations de la personne (les minuteurs en cours gardent leur échéance).
pub async fn save_upgrades(ctx: &Ctx, guild: &str, user: &str, upgrades: &Upgrades) -> Result<Result<(), String>> {
    if let Err(message) = upgrades.check() {
        return Ok(Err(message));
    }
    service::save_upgrades(&ctx.db, guild, user, upgrades, DbTime::now()).await?;
    ctx.events.publish(guild, Topic::Minuteurs);
    Ok(Ok(()))
}

/// Change une durée de référence du serveur ; renvoie (avant, après). Les
/// minuteurs en cours gardent leur échéance.
pub async fn set_setting(
    ctx: &Ctx,
    guild: &str,
    setting: Setting,
    value: i64,
    by: &str,
) -> Result<Result<(i64, i64), String>> {
    if let Err(message) = setting.check(value) {
        return Ok(Err(message));
    }
    let before = service::durations(&ctx.db, guild).await?.get(setting);
    service::set_setting(&ctx.db, guild, setting, value, by, DbTime::now()).await?;
    ctx.events.publish(guild, Topic::Minuteurs);
    Ok(Ok((before, value)))
}
