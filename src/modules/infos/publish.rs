//! Publication des panneaux d'information : un message par panneau, édité à
//! chaque changement et republié s'il a disparu. Les droits du bot sont
//! vérifiés dans le cache avant d'écrire ; un panneau non publié (droit
//! manquant, refus de Discord) est tracé et renvoyé à l'appelant, qui le dit,
//! sans faire échouer l'action qui a précédé.

use super::{Kind, publish_problem, service, service::Panel, views};
use crate::{
    context::Ctx,
    discord::{
        messages::{self, Outgoing, parse_id},
        rights::{self, Problem},
    },
    events::Topic,
};
use twilight_model::id::marker::ChannelMarker;

/// Ce qui empêche le bot de publier ou de tenir à jour le panneau dans son
/// salon, d'après ses droits dans le cache ; `None` : pas de salon, ou rien.
pub fn problem(ctx: &Ctx, panel: &Panel) -> Option<Problem> {
    let channel = panel.channel_id.as_deref()?;
    let granted = rights::bot_in_channel(ctx, channel);
    publish_problem(panel.kind, rights::channel(ctx, channel), granted, panel.message_id.is_some())
}

/// Met à jour les trois panneaux et le site en direct. Renvoie ce qui a
/// empêché de publier chaque panneau en échec, pour le dire à qui a déclenché
/// la mise à jour (au lieu d'un ✅ trompeur).
pub async fn refresh(ctx: &Ctx, guild: &str) -> Vec<(Kind, Problem)> {
    ctx.events.publish(guild, Topic::Infos);
    let mut problems = Vec::new();
    for kind in Kind::ALL {
        if let Some(problem) = refresh_one(ctx, guild, kind).await {
            problems.push((kind, problem));
        }
    }
    problems
}

/// Met à jour un seul panneau et le site en direct (enregistrement depuis le
/// site) ; `Some` : ce qui l'a empêché.
pub async fn refresh_panel(ctx: &Ctx, guild: &str, kind: Kind) -> Option<Problem> {
    ctx.events.publish(guild, Topic::Infos);
    refresh_one(ctx, guild, kind).await
}

/// `Some` : panneau non publié (ou pas à jour), pour une raison que le staff peut corriger.
async fn refresh_one(ctx: &Ctx, guild: &str, kind: Kind) -> Option<Problem> {
    let panel = match service::get(&ctx.db, guild, kind).await {
        Ok(panel) => panel,
        Err(error) => {
            tracing::warn!(%guild, kind = kind.code(), ?error, "panneau d'information : lecture impossible");
            return None;
        }
    };
    let channel = panel.channel_id.as_deref()?;
    let channel_id = parse_id::<ChannelMarker>(channel)?;
    // Droits manquants d'après le cache : rien n'est tenté, le staff sait quoi donner.
    if let Some(problem) = problem(ctx, &panel) {
        tracing::info!(%guild, kind = kind.code(), %channel_id, "panneau d'information : droits du bot insuffisants");
        return Some(problem);
    }
    let (embed, components) = views::panel(kind, &panel.texts(), ctx.application_id.get());
    let message = Outgoing::embeds(vec![embed]).with_components(components);
    let known = panel.message_id.as_deref().and_then(parse_id);
    match messages::upsert(ctx, channel_id, known, &message).await {
        Ok(Some(message_id)) => {
            // Le panneau est publié : un échec ici est seulement tracé.
            if let Err(error) = service::set_message(&ctx.db, guild, kind, &message_id.to_string()).await {
                tracing::error!(%guild, kind = kind.code(), ?error, "panneau d'information publié, message non noté");
            }
            None
        }
        Ok(None) => None,
        // Refus de Discord malgré le cache (droit retiré à l'instant, salon supprimé…).
        Err(error) => {
            tracing::warn!(%guild, kind = kind.code(), %channel_id, ?error, "panneau d'information refusé par Discord");
            Some(rights::refused(ctx, &kind.what(), channel, known.is_some(), &error))
        }
    }
}
