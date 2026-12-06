//! Droits du bot dans un salon, lus dans le cache : avant de publier ou de
//! tenir à jour un message permanent (panneau, accueil), et dans `/config etat`.
//! Le message dit quel droit manque et où le donner.

use crate::{context::Ctx, discord::messages::parse_id};
use twilight_model::{guild::Permissions, id::marker::ChannelMarker};

/// Ce qui empêche le bot de publier `what` dans un salon (identifiant en
/// texte) avec les droits `needed` : [`check`] en service, une fonction pure
/// dans les tests de `/config etat`.
pub type PostCheck<'a> = &'a dyn Fn(&str, &str, Permissions) -> Option<String>;

/// Publier un message à embed : voir le salon, y écrire, intégrer des liens.
pub const POST_EMBED: Permissions =
    Permissions::VIEW_CHANNEL.union(Permissions::SEND_MESSAGES).union(Permissions::EMBED_LINKS);

/// Publier un message texte, sans embed.
pub const POST_TEXT: Permissions = Permissions::VIEW_CHANNEL.union(Permissions::SEND_MESSAGES);

/// Droits vérifiés, avec leur nom dans Discord, dans l'ordre où on les règle.
const LABELS: [(Permissions, &str); 4] = [
    (Permissions::VIEW_CHANNEL, "Voir le salon"),
    (Permissions::SEND_MESSAGES, "Envoyer des messages"),
    (Permissions::EMBED_LINKS, "Intégrer des liens"),
    (Permissions::READ_MESSAGE_HISTORY, "Voir les anciens messages"),
];

/// Noms Discord des droits de `needed` absents de `granted`.
pub fn missing(granted: Permissions, needed: Permissions) -> Vec<&'static str> {
    LABELS.iter().filter(|(perm, _)| needed.contains(*perm) && !granted.contains(*perm)).map(|(_, l)| *l).collect()
}

/// « « A » », « « A » et « B » », « « A », « B » et « C » ».
fn listed(labels: &[&str]) -> String {
    let quoted: Vec<String> = labels.iter().map(|l| format!("« {l} »")).collect();
    match quoted.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} et {last}", rest.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

/// Ce qui empêche le bot de publier `what` (« le panneau Règlement ») dans
/// `channel` (« #règlement »), d'après ses droits `granted` ; `None` : rien,
/// ou droits inconnus (Discord tranchera, l'échec éventuel est remonté).
pub fn post_problem(what: &str, channel: &str, granted: Option<Permissions>, needed: Permissions) -> Option<String> {
    let missing = missing(granted?, needed);
    let (pronoun, right) = match missing.len() {
        0 => return None,
        1 => ("ce", "droit"),
        _ => ("ces", "droits"),
    };
    Some(format!(
        "Je ne peux pas publier {what} dans {channel} : il me manque {}. Donne {pronoun} {right} à mon rôle dans le \
         salon ou sa catégorie.",
        listed(&missing)
    ))
}

/// Droits du bot dans un salon, d'après le cache.
pub fn bot_in_channel(ctx: &Ctx, channel: &str) -> Option<Permissions> {
    let channel_id = parse_id::<ChannelMarker>(channel)?;
    ctx.cache.permissions().in_channel(ctx.bot_user_id, channel_id).ok()
}

/// [`post_problem`] d'après le cache : droits du bot dans `channel`, salon nommé.
pub fn check(ctx: &Ctx, what: &str, channel: &str, needed: Permissions) -> Option<String> {
    post_problem(what, &channel_label(ctx, channel), bot_in_channel(ctx, channel), needed)
}

/// Salon nommé pour un texte lisible sur Discord comme sur le site :
/// « #nom » d'après le cache, à défaut sa mention.
pub fn channel_label(ctx: &Ctx, channel: &str) -> String {
    parse_id::<ChannelMarker>(channel)
        .and_then(|id| ctx.cache.channel(id))
        .and_then(|c| c.name.clone())
        .map_or_else(|| format!("<#{channel}>"), |name| format!("#{name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_message_names_the_channel_and_each_missing_right() {
        let view = Permissions::VIEW_CHANNEL;
        assert_eq!(
            post_problem("le panneau Règlement", "#règlement", Some(view | Permissions::EMBED_LINKS), POST_EMBED)
                .as_deref(),
            Some(
                "Je ne peux pas publier le panneau Règlement dans #règlement : il me manque « Envoyer des messages ». \
                 Donne ce droit à mon rôle dans le salon ou sa catégorie."
            )
        );
        let none = post_problem("x", "#a", Some(Permissions::empty()), POST_EMBED).unwrap();
        assert!(
            none.contains("« Voir le salon », « Envoyer des messages » et « Intégrer des liens ». Donne ces droits"),
            "{none}"
        );
        assert_eq!(post_problem("x", "#a", Some(POST_EMBED), POST_EMBED), None);
        assert_eq!(post_problem("x", "#a", Some(Permissions::all()), POST_EMBED), None, "administrateur");
        assert_eq!(post_problem("x", "#a", None, POST_EMBED), None, "droits inconnus : Discord tranche");
        assert_eq!(missing(POST_TEXT, POST_TEXT | Permissions::READ_MESSAGE_HISTORY), ["Voir les anciens messages"]);
    }
}
