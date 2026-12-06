//! Parcours de l'alerte raid communs à Discord et au site : déclarer une base,
//! lancer une alerte (premiers prévenus, appel au rôle), « J'arrive », clore,
//! rôle Défense. Chaque parcours renvoie soit le résultat, soit un message
//! d'erreur prêt à montrer ; la vérification des droits et le journal restent
//! à l'appelant (interaction ou requête).

use super::{
    ATTACKER_MAX, Outcome, clan_defenders, config, districts, first_wave, may_close, may_raise, parse_spot, publish,
    service::{self, Alert, Base, Raised, Responded},
    views,
};
use crate::{
    context::Ctx,
    discord::messages::{Outgoing, parse_id},
    modules::{
        notifications::{
            Kind,
            send::{self, Notice},
        },
        permissions::service as permissions,
        steam,
    },
    util::time::DbTime,
};
use anyhow::Result;
use std::collections::HashSet;
use twilight_http::request::AuditLogReason as _;
use twilight_model::id::marker::RoleMarker;

pub const NO_ALERT: &str = "Cette alerte n'existe pas (ou plus) sur ce serveur.";
pub const NO_BASE: &str = "Cette base n'est pas déclarée sur un cycle en cours.";
pub const NOT_TITULAR: &str = "Seuls les titulaires d'une équipe déclarent sa base ; un Lieutenant peut la corriger.";
pub const ROLE_REFUSED: &str = "Le bot ne peut pas changer ce rôle : il lui faut « Gérer les rôles », et son rôle \
                                 doit être au-dessus du rôle Défense. Un admin vérifie avec `/config etat`.";
pub const NOT_CLOSER: &str =
    "Seuls la personne qui a lancé l'alerte, un défenseur (« J'arrive ») ou un Lieutenant peuvent la clore.";
pub const ATTACKER_TOO_LONG: &str = "Le clan attaquant tient en 60 caractères.";
pub const UNSAFE_DEFENSE_ROLE: &str = "Le rôle Défense réglé ne peut plus être activé (il ouvre des droits ou a \
                                       disparu) : préviens un admin, le détail est dans `/config etat`.";
pub const NO_DEFENSE_ROLE: &str =
    "Aucun rôle Défense n'est réglé : un admin le règle avec `/config raid role_defense:@…`.";

/// Rôle appelé au bout d'une minute sans réponse : Défense, ou à défaut le rôle membre.
pub fn escalation_role<'a>(defense: Option<&'a str>, member: Option<&'a str>) -> Option<&'a str> {
    defense.or(member)
}

/// Emplacement saisi : district (« Fall Rock T2 », ou nom et niveau à part), colonie.
pub struct SpotForm<'a> {
    pub district: &'a str,
    pub tier: Option<i64>,
    pub colony: Option<i64>,
}

/// Déclare ou corrige la base d'une équipe. Un titulaire déclare la sienne ; le staff, n'importe laquelle.
/// Un district nouveau rejoint le référentiel du serveur avec son niveau.
pub async fn save_base(
    ctx: &Ctx,
    guild: &str,
    team_id: &str,
    form: &SpotForm<'_>,
    by: &str,
    manager: bool,
) -> Result<Result<Base, String>> {
    let spot = match parse_spot(form.district, form.tier, form.colony) {
        Ok(spot) => spot,
        Err(message) => return Ok(Err(message)),
    };
    if !manager && !service::titular_teams(&ctx.db, guild, by).await?.iter().any(|(id, _)| id == team_id) {
        return Ok(Err(NOT_TITULAR.to_owned()));
    }
    // Les gardes passent avant le référentiel : un refus n'y laisse pas de district orphelin.
    let Some(left) = service::open_team_district(&ctx.db, guild, team_id).await? else {
        return Ok(Err(NO_TEAM.to_owned()));
    };
    let now = DbTime::now();
    let district = match districts::service::resolve(&ctx.db, guild, &spot.district, by, now).await? {
        Ok(district) => district,
        Err(message) => return Ok(Err(message)),
    };
    let Some(base) = service::save_base(&ctx.db, guild, team_id, (&district, spot.colony), by, now).await? else {
        districts::service::prune(&ctx.db, guild, &district.id).await?;
        return Ok(Err(NO_TEAM.to_owned()));
    };
    // La base quitte un district : il disparaît si plus rien ne s'en sert.
    if let Some(left) = left.filter(|left| *left != district.id) {
        districts::service::prune(&ctx.db, guild, &left).await?;
    }
    publish::refresh_panel(ctx, guild).await;
    Ok(Ok(base))
}

pub const NO_TEAM: &str = "Cette équipe n'existe pas (ou plus) sur ce serveur.";
pub const NO_DISTRICT: &str = "Ce district n'existe pas (ou plus) sur ce serveur : choisis-le dans la liste proposée.";

/// Corrige un district (nom, niveau) ; le nom d'un autre district fusionne les
/// deux. Bases et cibles suivent : panneau d'alerte et fiches des cibles ouvertes
/// sont remis à jour.
pub async fn correct_district(
    ctx: &Ctx,
    guild: &str,
    id: &str,
    (name, tier): (Option<&str>, Option<i64>),
    by: &str,
) -> Result<Result<districts::service::Corrected, String>> {
    let Some(current) = districts::service::get(&ctx.db, guild, id).await? else {
        return Ok(Err(NO_DISTRICT.to_owned()));
    };
    let input = match districts::parse(name.unwrap_or(&current.name), tier) {
        Ok(input) => input,
        Err(message) => return Ok(Err(message)),
    };
    let corrected = districts::service::correct(&ctx.db, guild, id, &input.name, input.tier, by, DbTime::now()).await?;
    let target = match &corrected {
        districts::service::Corrected::Updated(district)
        | districts::service::Corrected::Merged { into: district, .. } => district.id.clone(),
        districts::service::Corrected::Unchanged(_) => return Ok(Ok(corrected)),
        districts::service::Corrected::NotFound => return Ok(Err(NO_DISTRICT.to_owned())),
    };
    publish::refresh_panel(ctx, guild).await;
    let cibles = crate::modules::cibles::service::open_in_district(&ctx.db, guild, &target).await?;
    crate::modules::cibles::publish::refresh_many(ctx, guild, &cibles).await;
    Ok(Ok(corrected))
}

/// Retire un district que plus aucune base ni cible n'utilise.
pub async fn remove_district(ctx: &Ctx, guild: &str, id: &str) -> Result<Result<districts::Named, String>> {
    Ok(match districts::service::remove(&ctx.db, guild, id).await? {
        districts::service::Removed::Done(district) => {
            // Rien d'autre à remettre à jour : la liste du site suffit.
            ctx.events.publish(guild, crate::events::Topic::Raid);
            Ok(district)
        }
        districts::service::Removed::NotFound => Err(NO_DISTRICT.to_owned()),
        districts::service::Removed::InUse(listed) => Err(views::district_in_use(&listed)),
    })
}

/// Lance une alerte : anti-abus, message, vocal, premiers prévenus (selon leurs
/// notifications) ; personne de prévenu : appel au rôle tout de suite.
pub async fn raise(ctx: &Ctx, guild: &str, base_id: &str, by: &str, manager: bool) -> Result<Result<Alert, String>> {
    let now = DbTime::now();
    let Some(base) = service::bases(&ctx.db, guild).await?.into_iter().find(|b| b.id == base_id) else {
        return Ok(Err(NO_BASE.to_owned()));
    };
    let settings = config::get(&ctx.db, guild).await?;
    let recent = service::recent(&ctx.db, guild, &base.id, by, now).await?;
    if let Err(message) = may_raise(settings.limits(), &recent, manager, now) {
        return Ok(Err(message));
    }
    let alert = match service::raise(&ctx.db, guild, &base, by, now).await? {
        Raised::New(alert) => alert,
        Raised::AlreadyOpen(_) => {
            return Ok(Err("Une alerte est déjà en cours sur cette base : rejoins-la avec « J'arrive ».".to_owned()));
        }
    };
    if let Err(error) = publish::publish_new(ctx, &alert).await {
        tracing::warn!(%guild, alert_id = %alert.id, ?error, "alerte raid : publication impossible");
    }
    open_voice(ctx, &alert).await;
    let alert = service::get(&ctx.db, guild, &alert.id).await?.unwrap_or(alert);
    let link = publish::link(ctx, &alert).await?;
    let defenders = defenders(ctx, guild, settings.defense_role_id.as_deref()).await?;
    let wave = first_wave(&defenders, &in_game(ctx, guild).await?, by);
    // Chacun est prévenu selon ses notifications : message privé, mention dans le salon d'alerte, ou rien.
    let call = |users: &[String]| views::first_wave_call(&alert, users);
    let notice = Notice {
        dm: Outgoing::text(views::first_wave_dm(&alert, link.as_deref())),
        channel: settings.channel_id.as_deref().and_then(parse_id),
        mention: &call,
    };
    let warned = send::deliver(ctx, guild, Kind::RaidAlert, &wave, &notice).await?.reached();
    service::set_warned(&ctx.db, guild, &alert.id, warned.len(), None).await?;
    // Personne de prévenu (aucun défenseur en jeu, ou tous en « Rien » ou en silence) : appel au rôle tout de
    // suite. L'appel au rôle est collectif et passe outre les réglages personnels.
    if warned.is_empty() {
        // L'alerte existe déjà : un appel refusé est tracé (la tâche de fond le retente), pas remonté.
        if let Err(error) = escalate(ctx, &alert).await {
            tracing::warn!(%guild, alert_id = %alert.id, ?error, "alerte raid : appel au rôle impossible");
        }
    }
    publish::refresh(ctx, guild, &alert.id).await;
    Ok(Ok(service::get(&ctx.db, guild, &alert.id).await?.unwrap_or(alert)))
}

async fn open_voice(ctx: &Ctx, alert: &Alert) {
    let channel = match publish::open_voice(ctx, alert).await {
        Ok(channel) => channel,
        Err(error) => {
            tracing::warn!(guild = %alert.guild_id, alert_id = %alert.id, ?error, "vocal de défense : création impossible");
            None
        }
    };
    let Some(channel) = channel else { return };
    match service::record_voice(&ctx.db, &alert.guild_id, &alert.id, &channel).await {
        Ok(true) => {}
        // Close entre-temps : le vocal ne sert plus.
        Ok(false) => {
            publish::drop_voice(ctx, &channel).await;
        }
        Err(error) => tracing::warn!(alert_id = %alert.id, ?error, "vocal de défense : enregistrement impossible"),
    }
}

/// Porteurs du rôle Défense qui sont du clan.
async fn defenders(ctx: &Ctx, guild: &str, role: Option<&str>) -> Result<Vec<String>> {
    let (Some(guild_id), Some(role)) = (parse_id(guild), role.and_then(parse_id::<RoleMarker>)) else {
        return Ok(Vec::new());
    };
    let roles = permissions::roles(&ctx.db, guild).await?;
    Ok(clan_defenders(publish::role_holders(ctx, guild_id, role), &roles))
}

/// Membres liés vus en jeu en ce moment.
async fn in_game(ctx: &Ctx, guild: &str) -> Result<HashSet<String>> {
    Ok(steam::service::roster(&ctx.db, guild)
        .await?
        .into_iter()
        .filter(|presence| presence.state == steam::State::InGame)
        .map(|presence| presence.link.user_id)
        .collect())
}

/// Appel à tout le rôle Défense (ou au rôle membre), une seule fois par alerte.
pub async fn escalate(ctx: &Ctx, alert: &Alert) -> Result<bool> {
    let guild = &alert.guild_id;
    if !service::mark_escalated(&ctx.db, guild, &alert.id, DbTime::now()).await? {
        return Ok(false);
    }
    let defense = config::get(&ctx.db, guild).await?.defense_role_id;
    let member = permissions::roles(&ctx.db, guild).await?.member;
    if let Some(role) = escalation_role(defense.as_deref(), member.as_deref()).and_then(parse_id::<RoleMarker>) {
        let link = publish::link(ctx, alert).await?;
        let text = views::escalation_call(alert, &role.to_string(), link.as_deref());
        if let Err(error) = publish::call_role(ctx, guild, &text, role).await {
            // Personne n'a été appelé : l'appel redevient à faire.
            service::unmark_escalated(&ctx.db, guild, &alert.id).await?;
            return Err(error);
        }
    }
    publish::refresh(ctx, guild, &alert.id).await;
    Ok(true)
}

/// « J'arrive » sur une alerte ouverte.
pub async fn respond(ctx: &Ctx, guild: &str, alert_id: &str, user: &str) -> Result<Result<Alert, String>> {
    match service::respond(&ctx.db, guild, alert_id, user, DbTime::now()).await? {
        Responded::NoAlert => return Ok(Err(NO_ALERT.to_owned())),
        Responded::Closed => return Ok(Err("Cette alerte est close.".to_owned())),
        Responded::Added | Responded::Already => {}
    }
    publish::refresh(ctx, guild, alert_id).await;
    Ok(service::get(&ctx.db, guild, alert_id).await?.ok_or_else(|| NO_ALERT.to_owned()))
}

/// Clôt une alerte : qui l'a lancée, un défenseur ou le staff. Le vocal disparaît.
pub async fn close(
    ctx: &Ctx,
    guild: &str,
    alert_id: &str,
    (outcome, attacker): (Outcome, Option<&str>),
    by: &str,
    manager: bool,
) -> Result<Result<Alert, String>> {
    let Some(alert) = service::get(&ctx.db, guild, alert_id).await? else { return Ok(Err(NO_ALERT.to_owned())) };
    if !alert.is_open() {
        return Ok(Err("Cette alerte est déjà close.".to_owned()));
    }
    let responders = service::responders(&ctx.db, guild, alert_id).await?;
    if !may_close(by, &alert.raised_by, &responders, manager) {
        return Ok(Err(NOT_CLOSER.to_owned()));
    }
    let attacker = attacker.map(str::trim).filter(|a| !a.is_empty());
    if attacker.is_some_and(|a| a.chars().count() > ATTACKER_MAX) {
        return Ok(Err(ATTACKER_TOO_LONG.to_owned()));
    }
    let Some(closed) =
        service::close(&ctx.db, guild, alert_id, Some(by), Some(outcome), attacker, DbTime::now()).await?
    else {
        return Ok(Err("Cette alerte est déjà close.".to_owned()));
    };
    Ok(Ok(after_close(ctx, closed).await?))
}

/// Close d'office d'une alerte oubliée (tâche de fond).
pub async fn auto_close(ctx: &Ctx, alert: &Alert) -> Result<bool> {
    let Some(closed) = service::close(&ctx.db, &alert.guild_id, &alert.id, None, None, None, DbTime::now()).await?
    else {
        return Ok(false);
    };
    after_close(ctx, closed).await?;
    Ok(true)
}

async fn after_close(ctx: &Ctx, closed: Alert) -> Result<Alert> {
    let guild = closed.guild_id.clone();
    if let Some(voice) = &closed.voice_channel_id
        && publish::drop_voice(ctx, voice).await
    {
        service::forget_voice(&ctx.db, &guild, &closed.id).await?;
    }
    publish::refresh(ctx, &guild, &closed.id).await;
    // Défenses, temps de réponse et résultats du clan : le panneau des classements suit.
    crate::modules::stats::panel::request(&guild);
    Ok(service::get(&ctx.db, &guild, &closed.id).await?.unwrap_or(closed))
}

/// Active (`Some(true)`), coupe (`Some(false)`) ou bascule (`None`) le rôle
/// Défense de `user`. Renvoie l'état final : `true`, la personne est prévenue.
pub async fn set_defense(ctx: &Ctx, guild: &str, user: &str, want: Option<bool>) -> Result<Result<bool, String>> {
    let role = config::get(&ctx.db, guild).await?.defense_role_id;
    let (Some(guild_id), Some(user_id), Some(role)) =
        (parse_id(guild), parse_id(user), role.as_deref().and_then(parse_id::<RoleMarker>))
    else {
        return Ok(Err(NO_DEFENSE_ROLE.to_owned()));
    };
    let has = match ctx.cache.member(guild_id, user_id) {
        Some(member) => member.roles().contains(&role),
        None => ctx.http.guild_member(guild_id, user_id).await?.model().await?.roles.contains(&role),
    };
    let target = want.unwrap_or(!has);
    if target == has {
        return Ok(Ok(has));
    }
    // Couper reste toujours permis ; activer un rôle devenu dangereux, jamais.
    // Le détail du refus s'adresse à l'admin (`/config raid`, `/config etat`) : ici, la personne ne peut que le prévenir.
    if target && config::role_refusal(ctx, guild_id, &role.to_string()).await?.is_some() {
        return Ok(Err(UNSAFE_DEFENSE_ROLE.to_owned()));
    }
    let done = if target {
        ctx.http.add_guild_member_role(guild_id, user_id, role).reason("Rôle Défense activé").await
    } else {
        ctx.http.remove_guild_member_role(guild_id, user_id, role).reason("Rôle Défense coupé").await
    };
    match done {
        Ok(_) => {
            ctx.events.publish(guild, crate::events::Topic::Raid);
            Ok(Ok(target))
        }
        Err(error) => {
            tracing::warn!(%guild, %error, "rôle Défense : changement impossible");
            Ok(Err(ROLE_REFUSED.to_owned()))
        }
    }
}

/// La personne porte-t-elle le rôle Défense ? `None` sans rôle réglé.
pub fn has_defense(ctx: &Ctx, guild: &str, user: &str, role: Option<&str>) -> Option<bool> {
    let (guild_id, user_id, role) = (parse_id(guild)?, parse_id(user)?, role.and_then(parse_id::<RoleMarker>)?);
    Some(ctx.cache.member(guild_id, user_id).is_some_and(|member| member.roles().contains(&role)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_attacker_limit_in_the_message_is_the_real_one() {
        assert!(ATTACKER_TOO_LONG.contains(&ATTACKER_MAX.to_string()));
    }

    #[test]
    fn the_defense_role_is_called_or_else_the_whole_clan() {
        assert_eq!(escalation_role(Some("1"), Some("2")), Some("1"));
        assert_eq!(escalation_role(None, Some("2")), Some("2"));
        assert_eq!(escalation_role(None, None), None);
    }
}
