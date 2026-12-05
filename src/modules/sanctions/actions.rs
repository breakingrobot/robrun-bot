//! Parcours partagés par `/sanction` et le site : mêmes vérifications, même
//! message privé, même événement en direct. Le journal et le droit (niveau ou
//! rôle Modo, garde membre de l'auteur et du membre visé) restent à l'appelant,
//! qui répond chacun à sa façon.

use super::{
    Kind, LIFT_REASON_MAX, NO_SANCTION, REASON_MAX, clean_optional, clean_reason, lift_refusal,
    service::{self, NewSanction, Person, Sanction},
    target_refusal, warning_message,
};
use crate::{
    context::Ctx,
    discord::messages::{Outgoing, parse_id},
    events::Topic,
    util::time::DbTime,
};
use anyhow::Result;
use twilight_model::id::{
    Id,
    marker::{GuildMarker, UserMarker},
};

/// Le membre déjà vérifié (dans le clan) ; `Err` : refus à montrer tel quel.
pub async fn sanction(
    ctx: &Ctx,
    guild_id: Id<GuildMarker>,
    target: Person<'_>,
    kind: Kind,
    reason: &str,
    author: Person<'_>,
    notify: bool,
) -> Result<Result<Sanction, String>> {
    let reason = match clean_reason(reason, REASON_MAX) {
        Ok(reason) => reason,
        Err(message) => return Ok(Err(message)),
    };
    if let Some(refusal) = target_refusal(target.id, author.id) {
        return Ok(Err(refusal.to_owned()));
    }
    let guild = guild_id.to_string();
    let new = NewSanction { target, kind, reason: &reason, author };
    let mut sanction = service::create(&ctx.db, &guild, &new, DbTime::now()).await?;
    if kind == Kind::Warning && notify {
        let delivered = notify_member(ctx, guild_id, &sanction).await;
        // La sanction existe déjà : un échec ici ne doit priver ni du journal ni du direct.
        if let Err(error) = service::set_notified(&ctx.db, &guild, &sanction.id, delivered).await {
            tracing::warn!(?error, "avertissement : remise du message privé non enregistrée");
        }
        sanction.notified = Some(delivered);
    }
    ctx.events.publish(guild_id, Topic::Sanctions);
    Ok(Ok(sanction))
}

/// Message privé de l'avertissement ; `false` si Discord le refuse.
async fn notify_member(ctx: &Ctx, guild_id: Id<GuildMarker>, sanction: &Sanction) -> bool {
    let Some(user_id) = parse_id::<UserMarker>(&sanction.user_id) else { return false };
    let guild_name = ctx.cache.guild(guild_id).map(|g| g.name().to_owned()).unwrap_or_else(|| "le serveur".to_owned());
    let message = Outgoing::text(warning_message(&guild_name, &sanction.reason));
    match crate::modules::steam::dm::send(ctx, user_id, &message).await {
        Ok(delivered) => delivered,
        Err(error) => {
            tracing::warn!(?error, %user_id, "avertissement : message privé impossible");
            false
        }
    }
}

/// Lève une sanction active de ce serveur.
pub async fn lift(
    ctx: &Ctx,
    guild_id: Id<GuildMarker>,
    id: &str,
    by: Person<'_>,
    reason: Option<&str>,
) -> Result<Result<Sanction, String>> {
    let reason = match clean_optional(reason, LIFT_REASON_MAX) {
        Ok(reason) => reason,
        Err(message) => return Ok(Err(message)),
    };
    let guild = guild_id.to_string();
    let Some(sanction) = service::get(&ctx.db, &guild, id.trim()).await? else {
        return Ok(Err(NO_SANCTION.to_owned()));
    };
    if let Some(refusal) = lift_refusal(&sanction, by.id) {
        return Ok(Err(refusal.to_owned()));
    }
    let Some(lifted) = service::lift(&ctx.db, &guild, &sanction.id, by, reason.as_deref(), DbTime::now()).await? else {
        return Ok(Err(super::ALREADY_LIFTED.to_owned()));
    };
    ctx.events.publish(guild_id, Topic::Sanctions);
    Ok(Ok(lifted))
}
