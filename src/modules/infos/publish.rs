//! Publication des panneaux d'information : un message par panneau, édité à
//! chaque changement et republié s'il a disparu. Les droits du bot sont
//! vérifiés dans le cache avant d'écrire ; un panneau non publié (droit
//! manquant, refus de Discord) est tracé et renvoyé à l'appelant, qui le dit,
//! sans faire échouer l'action qui a précédé.

use super::{Kind, publish_problem, service, service::Panel, views};
use crate::{
    context::Ctx,
    discord::{
        messages::{self, Outgoing, is_forbidden, is_not_found, is_rejected, parse_id},
        rights,
    },
    events::Topic,
};
use anyhow::Result;
use twilight_model::id::marker::ChannelMarker;

/// Ce qui empêche le bot de publier ou de tenir à jour le panneau dans son
/// salon, d'après ses droits dans le cache ; `None` : pas de salon, ou rien.
pub fn problem(ctx: &Ctx, panel: &Panel) -> Option<String> {
    let channel = panel.channel_id.as_deref()?;
    let granted = rights::bot_in_channel(ctx, channel);
    publish_problem(panel.kind, &rights::channel_label(ctx, channel), granted, panel.message_id.is_some())
}

/// Met à jour les trois panneaux et le site en direct. Renvoie ce qui a
/// empêché de publier chaque panneau en échec, pour le dire à qui a déclenché
/// la mise à jour (au lieu d'un ✅ trompeur).
pub async fn refresh(ctx: &Ctx, guild: &str) -> Vec<(Kind, String)> {
    ctx.events.publish(guild, Topic::Infos);
    let mut problems = Vec::new();
    for kind in Kind::ALL {
        if let Some(problem) = refresh_kind(ctx, guild, kind).await {
            problems.push((kind, problem));
        }
    }
    problems
}

/// Met à jour un seul panneau et le site en direct (enregistrement depuis le
/// site) ; `Some` : ce qui l'a empêché.
pub async fn refresh_panel(ctx: &Ctx, guild: &str, kind: Kind) -> Option<String> {
    ctx.events.publish(guild, Topic::Infos);
    refresh_kind(ctx, guild, kind).await
}

async fn refresh_kind(ctx: &Ctx, guild: &str, kind: Kind) -> Option<String> {
    match refresh_one(ctx, guild, kind).await {
        Ok(problem) => problem,
        Err(error) => {
            tracing::warn!(%guild, kind = kind.code(), ?error, "panneau d'information : mise à jour impossible");
            Some(format!("Je n'ai pas pu mettre à jour le panneau {} : réessaie avec `/infos publier`.", kind.label()))
        }
    }
}

/// `Ok(Some(…))` : panneau non publié, pour une raison que le staff peut corriger.
async fn refresh_one(ctx: &Ctx, guild: &str, kind: Kind) -> Result<Option<String>> {
    let panel = service::get(&ctx.db, guild, kind).await?;
    let Some(channel_id) = panel.channel_id.as_deref().and_then(parse_id::<ChannelMarker>) else {
        return Ok(None);
    };
    // Droits manquants d'après le cache : rien n'est tenté, le staff sait quoi donner.
    if let Some(problem) = problem(ctx, &panel) {
        tracing::info!(%guild, kind = kind.code(), %channel_id, "panneau d'information : droits du bot insuffisants");
        return Ok(Some(problem));
    }
    let (embed, components) = views::panel(kind, &panel.texts(), ctx.application_id.get());
    let message = Outgoing::embeds(vec![embed]).with_components(components);
    let known = panel.message_id.as_deref().and_then(parse_id);
    let posted = match messages::upsert(ctx, channel_id, known, &message).await {
        Ok(posted) => posted,
        // Refus de Discord malgré le cache (droit retiré à l'instant, salon supprimé…).
        Err(error) => {
            let channel = rights::channel_label(ctx, &channel_id.to_string());
            let refusal = match error.downcast_ref::<twilight_http::Error>() {
                Some(http) if is_forbidden(http) => format!(
                    "Discord a refusé de publier le panneau {} dans {channel} : donne à mon rôle « Voir le salon », \
                     « Envoyer des messages », « Intégrer des liens » et « Voir les anciens messages » dans ce \
                     salon ou sa catégorie, puis `/infos publier`.",
                    kind.label()
                ),
                Some(http) if is_not_found(http) => format!(
                    "Salon {channel} introuvable (supprimé ?) : choisis-en un autre avec `{}`.",
                    super::config::channel_fix(kind)
                ),
                Some(http) if is_rejected(http) => format!(
                    "Discord a refusé le panneau {} dans {channel} : vérifie ses textes et son image, puis \
                     `/infos publier`.",
                    kind.label()
                ),
                _ => return Err(error),
            };
            tracing::warn!(%guild, kind = kind.code(), %channel_id, ?error, "panneau d'information refusé par Discord");
            return Ok(Some(refusal));
        }
    };
    if let Some(message_id) = posted {
        service::set_message(&ctx.db, guild, kind, &message_id.to_string()).await?;
    }
    Ok(None)
}
