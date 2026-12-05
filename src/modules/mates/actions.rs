//! Parcours de la recherche de mates communs à Discord et au site : lancer,
//! rejoindre, quitter, clore, abonnements, suggestions. Chaque parcours
//! renvoie soit le résultat, soit un message d'erreur prêt à montrer ; la
//! vérification des droits et le journal restent à l'appelant.

use super::{
    Activity, LAUNCH_LIMITED, lonely_players, may_close, may_launch, parse_search,
    publish::{self, NoticeKind},
    service::{self, Joined, Launched, Left, Search},
    to_call, views,
};
use crate::{
    context::{Context, Ctx},
    modules::steam,
    util::time::DbTime,
};
use anyhow::Result;
use std::collections::HashSet;

pub const NO_SEARCH: &str = "Cette recherche n'existe pas (ou plus) sur ce serveur.";
pub const NOT_CLOSER: &str = "Seuls la personne qui a lancé la recherche ou un Lieutenant peuvent la clore.";
pub const BUSY: &str =
    "Tu es déjà dans une recherche en cours : attends qu'elle se remplisse ou quitte-la (`/mates quitter`).";
pub const ALREADY_CLOSED: &str = "Cette recherche est déjà close.";
/// Les refus de l'anti-abus commencent ainsi (le site en fait un 409).
pub fn is_limited(message: &str) -> bool {
    message.starts_with(LAUNCH_LIMITED)
}
pub const NOT_IN_SEARCH: &str = "Tu n'es dans aucune recherche en cours.";

/// Lance une recherche : publication, appel des abonnés de l'activité (en
/// tâche de fond).
pub async fn launch(
    ctx: &Context,
    guild: &str,
    (activity, size, note): (&str, Option<i64>, Option<&str>),
    host: &str,
) -> Result<Result<Search, String>> {
    let new = match parse_search(activity, size, note) {
        Ok(new) => new,
        Err(message) => return Ok(Err(message)),
    };
    let now = DbTime::now();
    let since = DbTime(now.0 - jiff::SignedDuration::from_hours(1));
    if let Err(message) = may_launch(&service::launched_since(&ctx.db, guild, host, since).await?, now) {
        return Ok(Err(message));
    }
    let search = match service::launch(&ctx.db, guild, &new, host, now).await? {
        Launched::New(search) => *search,
        Launched::Busy(_) => return Ok(Err(BUSY.to_owned())),
    };
    if let Err(error) = publish::publish_new(ctx, &search).await {
        tracing::warn!(%guild, search_id = %search.id, ?error, "recherche de mates : publication impossible");
    }
    let search = service::get(&ctx.db, guild, &search.id).await?.unwrap_or(search);
    let subscribers = service::subscribers(&ctx.db, guild, &search.activity).await?;
    let called = to_call(&subscribers, std::slice::from_ref(&search.host_id));
    if !called.is_empty() {
        let channel = super::config::get(&ctx.db, guild).await?.channel_id;
        let link = publish::link(channel.as_deref(), &search);
        let dm = views::subscriber_dm(&search, link.as_deref());
        // Appel en tâche de fond : avec beaucoup d'abonnés en message privé,
        // la réponse (site ou Discord) n'attend pas les envois.
        let (ctx, guild, search) = (ctx.clone(), guild.to_owned(), search.clone());
        tokio::spawn(async move {
            let text = |batch: &[String]| views::subscribers_call(&search, batch, link.as_deref());
            publish::notify(&ctx, &guild, NoticeKind::NewSearch { dm: &dm }, &called, text).await;
        });
    }
    publish::refresh_panel(ctx, guild).await;
    Ok(Ok(search))
}

/// Prend une place ; la dernière place forme le groupe (vocal, appel).
pub async fn join(ctx: &Ctx, guild: &str, search_id: &str, user: &str) -> Result<Result<Search, String>> {
    let complete = match service::join(&ctx.db, guild, search_id, user, DbTime::now()).await? {
        Joined::NoSearch => return Ok(Err(NO_SEARCH.to_owned())),
        Joined::Refused(message) => return Ok(Err(message)),
        Joined::Added { complete } => complete,
    };
    let Some(search) = service::get(&ctx.db, guild, search_id).await? else { return Ok(Err(NO_SEARCH.to_owned())) };
    if complete {
        formed(ctx, &search).await?;
    }
    publish::refresh(ctx, guild, search_id).await;
    Ok(service::get(&ctx.db, guild, search_id).await?.ok_or_else(|| NO_SEARCH.to_owned()))
}

/// Groupe complet : vocal temporaire, appel du groupe.
async fn formed(ctx: &Ctx, search: &Search) -> Result<()> {
    let guild = &search.guild_id;
    let members = service::members(&ctx.db, guild, &search.id).await?;
    let voice = match publish::open_voice(ctx, search, &members).await {
        Ok(voice) => voice,
        Err(error) => {
            tracing::warn!(%guild, search_id = %search.id, ?error, "vocal de groupe : création impossible");
            None
        }
    };
    if let Some(voice) = &voice {
        // Le groupe est formé quoi qu'il arrive : un échec ici est tracé, pas remonté.
        if let Err(error) = service::set_voice(&ctx.db, guild, &search.id, voice).await {
            tracing::warn!(%guild, search_id = %search.id, ?error, "vocal de groupe : enregistrement impossible");
        }
    }
    let text = |batch: &[String]| views::formed_call(search, batch, voice.as_deref());
    publish::notify(ctx, guild, NoticeKind::GroupFormed, &members, text).await;
    Ok(())
}

/// Rend sa place dans une recherche encore en cours.
pub async fn leave(ctx: &Ctx, guild: &str, search_id: &str, user: &str) -> Result<Result<Search, String>> {
    match service::leave(&ctx.db, guild, search_id, user).await? {
        Left::NoSearch => return Ok(Err(NO_SEARCH.to_owned())),
        Left::Refused(message) => return Ok(Err(message)),
        Left::Done => {}
    }
    publish::refresh(ctx, guild, search_id).await;
    Ok(service::get(&ctx.db, guild, search_id).await?.ok_or_else(|| NO_SEARCH.to_owned()))
}

/// Quitte la recherche en cours de la personne ; le lanceur l'annule.
pub async fn leave_current(ctx: &Ctx, guild: &str, user: &str) -> Result<Result<Search, String>> {
    let Some(search_id) = service::open_search_of(&ctx.db, guild, user).await? else {
        return Ok(Err(NOT_IN_SEARCH.to_owned()));
    };
    let Some(search) = service::get(&ctx.db, guild, &search_id).await? else { return Ok(Err(NO_SEARCH.to_owned())) };
    if search.host_id == user {
        return close(ctx, guild, &search_id, user, false).await;
    }
    leave(ctx, guild, &search_id, user).await
}

/// Clôt une recherche : son lanceur ou le staff.
pub async fn close(ctx: &Ctx, guild: &str, search_id: &str, by: &str, manager: bool) -> Result<Result<Search, String>> {
    let Some(search) = service::get(&ctx.db, guild, search_id).await? else { return Ok(Err(NO_SEARCH.to_owned())) };
    if !search.is_open() {
        return Ok(Err(ALREADY_CLOSED.to_owned()));
    }
    if !may_close(by, &search.host_id, manager) {
        return Ok(Err(NOT_CLOSER.to_owned()));
    }
    let Some(closed) = service::close(&ctx.db, guild, search_id, Some(by), DbTime::now()).await? else {
        return Ok(Err(ALREADY_CLOSED.to_owned()));
    };
    publish::refresh(ctx, guild, search_id).await;
    Ok(Ok(closed))
}

/// Close d'office (tâche de fond) : expirée, ou groupe formé depuis longtemps.
pub async fn auto_close(ctx: &Ctx, search: &Search) -> Result<bool> {
    if service::close(&ctx.db, &search.guild_id, &search.id, None, DbTime::now()).await?.is_none() {
        return Ok(false);
    }
    publish::refresh(ctx, &search.guild_id, &search.id).await;
    Ok(true)
}

/// Vérifie des codes d'activité saisis.
pub fn parse_activities(codes: &[String]) -> Result<Vec<&'static str>, String> {
    let mut parsed = Vec::with_capacity(codes.len());
    for code in codes {
        match Activity::find(code) {
            Some(activity) if !parsed.contains(&activity.code) => parsed.push(activity.code),
            Some(_) => {}
            None => return Err(format!("Activité inconnue : « {} ».", code.trim())),
        }
    }
    Ok(parsed)
}

/// Remplace les abonnements de `user`.
pub async fn set_subscriptions(
    ctx: &Ctx,
    guild: &str,
    user: &str,
    codes: &[String],
) -> Result<Result<Vec<String>, String>> {
    let codes = match parse_activities(codes) {
        Ok(codes) => codes,
        Err(message) => return Ok(Err(message)),
    };
    service::set_subscriptions(&ctx.db, guild, user, &codes, DbTime::now()).await?;
    ctx.events.publish(guild, crate::events::Topic::Mates);
    Ok(Ok(service::subscriptions(&ctx.db, guild, user).await?))
}

/// Joueurs en jeu sans équipe connectée, hors `viewer` et hors recherches en
/// cours. Les comptes Steam masqués n'apparaissent pas (comme « Qui est en jeu »).
pub async fn suggestions(ctx: &Ctx, guild: &str, viewer: &str) -> Result<Vec<String>> {
    let in_game: Vec<String> = steam::service::roster(&ctx.db, guild)
        .await?
        .into_iter()
        .filter(|presence| presence.state == steam::State::InGame && !presence.link.hidden)
        .map(|presence| presence.link.user_id)
        .collect();
    if in_game.is_empty() {
        return Ok(Vec::new());
    }
    let teammates = service::teammates(&ctx.db, guild).await?;
    let mut excluded: HashSet<String> = service::busy_users(&ctx.db, guild).await?;
    excluded.insert(viewer.to_owned());
    Ok(lonely_players(&in_game, &teammates, &excluded))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subscriptions_take_known_activities_once() {
        let codes = ["cargo", " RAID ", "cargo"].map(str::to_owned);
        assert_eq!(parse_activities(&codes), Ok(vec!["cargo", "raid"]));
        assert!(parse_activities(&["poker".to_owned()]).unwrap_err().contains("poker"));
        assert_eq!(parse_activities(&[]), Ok(vec![]));
    }
}
