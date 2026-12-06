//! Droits du bot dans un salon, lus dans le cache. Avant de publier un
//! panneau, le bot vérifie qu'il le pourra et nomme le droit qui manque,
//! plutôt que de répondre ✅ à un panneau jamais publié.

use crate::context::Ctx;
use twilight_model::{
    guild::Permissions,
    id::{Id, marker::ChannelMarker},
};

/// Droits qu'il faut au bot pour publier et tenir à jour un panneau, avec leur
/// nom dans les réglages de Discord. Éditer son propre message ne demande pas
/// « Voir les anciens messages ».
pub const PANEL: [(Permissions, &str); 3] = [
    (Permissions::VIEW_CHANNEL, "Voir le salon"),
    (Permissions::SEND_MESSAGES, "Envoyer des messages"),
    (Permissions::EMBED_LINKS, "Intégrer des liens"),
];

/// Premier droit de `required` absent de `perms`, par son nom dans Discord.
pub fn missing(perms: Permissions, required: &[(Permissions, &'static str)]) -> Option<&'static str> {
    required.iter().find(|(permission, _)| !perms.contains(*permission)).map(|(_, name)| *name)
}

/// Ce qui empêche le bot de publier un panneau dans `<#channel>`, rédigé ;
/// `None` s'il le peut.
pub fn panel_refusal(perms: Permissions, channel: &str) -> Option<String> {
    missing(perms, &PANEL).map(|name| {
        format!(
            "Le bot n'a pas le droit « {name} » dans <#{channel}> : donne-le-lui dans les permissions du salon (ou \
             de sa catégorie), ou choisis un autre salon."
        )
    })
}

/// Droits du bot dans un salon ; aucun si le salon ou le bot manquent au
/// cache (le bot ne le voit pas).
pub fn bot_in(ctx: &Ctx, channel_id: Id<ChannelMarker>) -> Permissions {
    ctx.cache.permissions().in_channel(ctx.bot_user_id, channel_id).unwrap_or(Permissions::empty())
}

/// [`panel_refusal`] d'après le cache.
pub fn panel_problem(ctx: &Ctx, channel_id: Id<ChannelMarker>) -> Option<String> {
    panel_refusal(bot_in(ctx, channel_id), &channel_id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_refusal_names_the_first_missing_right() {
        let all = Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES | Permissions::EMBED_LINKS;
        assert_eq!(panel_refusal(all, "5"), None);
        assert_eq!(panel_refusal(Permissions::ADMINISTRATOR | all, "5"), None);
        let hidden = panel_refusal(Permissions::empty(), "5").unwrap();
        assert!(hidden.contains("« Voir le salon »") && hidden.contains("<#5>"), "{hidden}");
        let mute = panel_refusal(Permissions::VIEW_CHANNEL | Permissions::EMBED_LINKS, "5").unwrap();
        assert!(mute.contains("« Envoyer des messages »"), "{mute}");
        let no_embed = panel_refusal(Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES, "5").unwrap();
        assert!(no_embed.contains("« Intégrer des liens »"), "{no_embed}");
        assert_eq!(missing(Permissions::empty(), &[]), None);
    }
}
