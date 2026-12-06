//! Droits du bot dans un salon, lus dans le cache : avant de publier ou de
//! tenir à jour un message permanent (panneau, accueil), et dans `/config etat`.
//! Un message que le bot n'a pas pu publier ([`Problem`]) se dit de trois
//! façons : sur Discord (tutoiement, mention du salon), sur le site
//! (vouvoiement, nom du salon) et en une ligne pour l'état de la configuration.

use crate::context::Ctx;
use crate::discord::messages::parse_id;
use twilight_http::error::ErrorType;
use twilight_model::{guild::Permissions, id::marker::ChannelMarker};

/// Contrôle d'un message à publier dans un salon (identifiant en texte) avec
/// les droits `needed` : [`check`] en service, une fonction pure dans les tests.
pub type PostCheck<'a> = &'a dyn Fn(&str, &str, Permissions) -> Option<Problem>;

/// Publier un message à embed : voir le salon, y écrire, intégrer des liens.
pub const POST_EMBED: Permissions =
    Permissions::VIEW_CHANNEL.union(Permissions::SEND_MESSAGES).union(Permissions::EMBED_LINKS);

/// Publier un message texte, sans embed.
pub const POST_TEXT: Permissions = Permissions::VIEW_CHANNEL.union(Permissions::SEND_MESSAGES);

/// Éditer un message à embed déjà publié : Discord ne demande pas d'écrire de
/// nouveau dans le salon. Le reste, il le tranche (un refus est remonté).
pub const UPDATE_EMBED: Permissions = Permissions::VIEW_CHANNEL.union(Permissions::EMBED_LINKS);

/// Droits vérifiés, avec leur nom dans Discord, dans l'ordre où on les règle.
const LABELS: [(Permissions, &str); 3] = [
    (Permissions::VIEW_CHANNEL, "Voir le salon"),
    (Permissions::SEND_MESSAGES, "Envoyer des messages"),
    (Permissions::EMBED_LINKS, "Intégrer des liens"),
];

/// Salon cité : identifiant, et nom d'après le cache.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Channel {
    pub id: String,
    pub name: Option<String>,
}

impl Channel {
    /// Mention, rendue par Discord.
    fn mention(&self) -> String {
        format!("<#{}>", self.id)
    }

    /// « #nom », lisible partout (le site ne rend pas les mentions).
    fn label(&self) -> String {
        self.name.as_ref().map_or_else(|| "un salon introuvable".to_owned(), |name| format!("#{name}"))
    }
}

/// Refus de Discord à l'envoi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// 403 : droit retiré, ou absent du cache.
    Forbidden,
    /// 404 : salon supprimé.
    NotFound,
    /// Autre 4xx : contenu refusé.
    Invalid,
    /// Limitation de débit, 5xx, réseau.
    Other,
}

impl Refusal {
    /// D'après le code HTTP de la réponse (`None` : pas de réponse).
    pub fn from_status(status: Option<u16>) -> Self {
        match status {
            Some(403) => Self::Forbidden,
            Some(404) => Self::NotFound,
            Some(status) if (400..500).contains(&status) && status != 429 => Self::Invalid,
            _ => Self::Other,
        }
    }

    /// D'après l'erreur d'un appel à Discord.
    pub fn of(error: &anyhow::Error) -> Self {
        let status = error.downcast_ref::<twilight_http::Error>().and_then(|http| match http.kind() {
            ErrorType::Response { status, .. } => Some(status.get()),
            _ => None,
        });
        Self::from_status(status)
    }
}

/// Ce qui a empêché la publication.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Blocked {
    /// Droits manquants d'après le cache (noms Discord) : rien n'a été tenté.
    Missing(Vec<&'static str>),
    Refused(Refusal),
}

/// Un message que le bot n'a pas pu publier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// « le panneau Règlement », « le message de bienvenue ».
    pub what: String,
    pub channel: Channel,
    /// Mise à jour d'un message déjà publié (sinon : premier envoi).
    pub update: bool,
    pub blocked: Blocked,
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

const RIGHTS: &str = "« Voir le salon », « Envoyer des messages », « Intégrer des liens »";

impl Problem {
    fn verb(&self) -> &'static str {
        if self.update { "mettre à jour" } else { "publier" }
    }

    /// « ce droit » ou « ces droits ».
    fn these(labels: &[&str]) -> &'static str {
        if labels.len() > 1 { "ces droits" } else { "ce droit" }
    }

    /// Pour une réponse sur Discord : tutoiement, salon mentionné.
    pub fn for_discord(&self) -> String {
        let (verb, what, channel) = (self.verb(), &self.what, self.channel.mention());
        match &self.blocked {
            Blocked::Missing(labels) => format!(
                "Je ne peux pas {verb} {what} dans {channel} : il me manque {}. Donne {} à mon rôle dans le salon ou \
                 sa catégorie.",
                listed(labels),
                Self::these(labels)
            ),
            Blocked::Refused(Refusal::Forbidden) => format!(
                "Discord a refusé de {verb} {what} dans {channel} : vérifie que mon rôle y a {RIGHTS} (salon ou \
                 catégorie)."
            ),
            Blocked::Refused(Refusal::NotFound) => {
                format!("Salon {channel} introuvable (supprimé ?) : je ne peux pas {verb} {what}. Choisis-en un autre.")
            }
            Blocked::Refused(Refusal::Invalid) => {
                format!("Discord a refusé {what} dans {channel} (contenu invalide) : vérifie ses textes et son image.")
            }
            Blocked::Refused(Refusal::Other) => format!(
                "Je n'ai pas pu {verb} {what} dans {channel} (Discord injoignable ?) : réessaie dans quelques minutes."
            ),
        }
    }

    /// Pour le site : vouvoiement, le bot à la troisième personne, salon nommé.
    pub fn for_site(&self) -> String {
        let (verb, what, channel) = (self.verb(), &self.what, self.channel.label());
        match &self.blocked {
            Blocked::Missing(labels) => format!(
                "Le bot ne peut pas {verb} {what} dans {channel} : il lui manque {}. Donnez {} à son rôle dans le \
                 salon ou sa catégorie.",
                listed(labels),
                Self::these(labels)
            ),
            Blocked::Refused(Refusal::Forbidden) => format!(
                "Discord a refusé de {verb} {what} dans {channel} : vérifiez que le rôle du bot y a {RIGHTS} (salon \
                 ou catégorie)."
            ),
            Blocked::Refused(Refusal::NotFound) => {
                format!("Salon introuvable (supprimé ?) : le bot ne peut pas {verb} {what}. Choisissez-en un autre.")
            }
            Blocked::Refused(Refusal::Invalid) => {
                format!("Discord a refusé {what} dans {channel} (contenu invalide) : vérifiez ses textes et son image.")
            }
            Blocked::Refused(Refusal::Other) => format!(
                "Le bot n'a pas pu {verb} {what} dans {channel} (Discord injoignable ?) : réessayez dans quelques \
                 minutes."
            ),
        }
    }

    /// Une ligne pour `/config etat` (Discord et site).
    pub fn short(&self) -> String {
        let channel = self.channel.label();
        match &self.blocked {
            Blocked::Missing(labels) => format!("il me manque {} dans {channel}", listed(labels)),
            Blocked::Refused(Refusal::Forbidden) => format!("Discord refuse l'envoi dans {channel}"),
            Blocked::Refused(Refusal::NotFound) => "salon introuvable".to_owned(),
            Blocked::Refused(Refusal::Invalid) => format!("contenu refusé par Discord dans {channel}"),
            Blocked::Refused(Refusal::Other) => "Discord injoignable".to_owned(),
        }
    }
}

/// Droits de `needed` absents de `granted` ; `None` : rien, ou droits inconnus
/// (Discord tranchera, un refus éventuel est remonté).
pub fn blocked(granted: Option<Permissions>, needed: Permissions) -> Option<Blocked> {
    let granted = granted?;
    let missing: Vec<_> =
        LABELS.iter().filter(|(perm, _)| needed.contains(*perm) && !granted.contains(*perm)).map(|(_, l)| *l).collect();
    (!missing.is_empty()).then_some(Blocked::Missing(missing))
}

/// Droits du bot dans un salon, d'après le cache.
pub fn bot_in_channel(ctx: &Ctx, channel: &str) -> Option<Permissions> {
    let channel_id = parse_id::<ChannelMarker>(channel)?;
    ctx.cache.permissions().in_channel(ctx.bot_user_id, channel_id).ok()
}

/// Salon d'après le cache.
pub fn channel(ctx: &Ctx, id: &str) -> Channel {
    let name = parse_id::<ChannelMarker>(id).and_then(|id| ctx.cache.channel(id)).and_then(|c| c.name.clone());
    Channel { id: id.to_owned(), name }
}

/// Droits manquants pour publier (ou mettre à jour, `update`) `what` dans `channel`, d'après le cache.
pub fn check(ctx: &Ctx, what: &str, channel_id: &str, needed: Permissions, update: bool) -> Option<Problem> {
    let blocked = blocked(bot_in_channel(ctx, channel_id), needed)?;
    Some(Problem { what: what.to_owned(), channel: channel(ctx, channel_id), update, blocked })
}

/// Refus de Discord à la publication de `what` dans `channel`.
pub fn refused(ctx: &Ctx, what: &str, channel_id: &str, update: bool, error: &anyhow::Error) -> Problem {
    let blocked = Blocked::Refused(Refusal::of(error));
    Problem { what: what.to_owned(), channel: channel(ctx, channel_id), update, blocked }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(update: bool, blocked: Blocked) -> Problem {
        let channel = Channel { id: "55".into(), name: Some("règlement".into()) };
        Problem { what: "le panneau Règlement".into(), channel, update, blocked }
    }

    #[test]
    fn the_missing_rights_are_listed_by_their_discord_names() {
        let view = Permissions::VIEW_CHANNEL;
        assert_eq!(
            blocked(Some(view | Permissions::EMBED_LINKS), POST_EMBED),
            Some(Blocked::Missing(vec!["Envoyer des messages"]))
        );
        assert_eq!(
            blocked(Some(Permissions::empty()), POST_EMBED),
            Some(Blocked::Missing(vec!["Voir le salon", "Envoyer des messages", "Intégrer des liens"]))
        );
        assert_eq!(blocked(Some(POST_EMBED), POST_EMBED), None);
        assert_eq!(blocked(Some(Permissions::all()), POST_EMBED), None, "administrateur");
        assert_eq!(blocked(None, POST_EMBED), None, "droits inconnus : Discord tranche");
        // Éditer un message déjà publié : Discord ne demande pas d'y écrire de nouveau.
        assert_eq!(blocked(Some(view | Permissions::EMBED_LINKS), UPDATE_EMBED), None);
        assert_eq!(blocked(Some(POST_TEXT), UPDATE_EMBED), Some(Blocked::Missing(vec!["Intégrer des liens"])));
    }

    #[test]
    fn the_discord_text_names_the_channel_the_right_and_where_to_give_it() {
        let missing = rules(false, Blocked::Missing(vec!["Envoyer des messages"]));
        assert_eq!(
            missing.for_discord(),
            "Je ne peux pas publier le panneau Règlement dans <#55> : il me manque « Envoyer des messages ». Donne ce \
             droit à mon rôle dans le salon ou sa catégorie."
        );
        let two = rules(true, Blocked::Missing(vec!["Voir le salon", "Intégrer des liens"]));
        assert!(
            two.for_discord().starts_with(
                "Je ne peux pas mettre à jour le panneau Règlement dans <#55> : il me manque « Voir le salon » et \
                 « Intégrer des liens ». Donne ces droits"
            ),
            "{}",
            two.for_discord()
        );
    }

    #[test]
    fn the_site_text_uses_the_channel_name_and_never_says_tu() {
        let missing = rules(false, Blocked::Missing(vec!["Envoyer des messages"]));
        assert_eq!(
            missing.for_site(),
            "Le bot ne peut pas publier le panneau Règlement dans #règlement : il lui manque « Envoyer des messages ». \
             Donnez ce droit à son rôle dans le salon ou sa catégorie."
        );
        let unknown = Problem { channel: Channel { id: "55".into(), name: None }, ..missing };
        assert!(unknown.for_site().contains("dans un salon introuvable"), "{}", unknown.for_site());
        for refusal in [Refusal::Forbidden, Refusal::NotFound, Refusal::Invalid, Refusal::Other] {
            let text = rules(true, Blocked::Refused(refusal)).for_site();
            assert!(!text.contains("<#") && !text.contains(" tu ") && !text.contains("-toi"), "{text}");
        }
    }

    #[test]
    fn the_short_detail_fits_the_status_line() {
        assert_eq!(
            rules(false, Blocked::Missing(vec!["Envoyer des messages"])).short(),
            "il me manque « Envoyer des messages » dans #règlement"
        );
    }

    #[test]
    fn each_discord_refusal_says_what_to_do() {
        assert_eq!(Refusal::from_status(Some(403)), Refusal::Forbidden);
        assert_eq!(Refusal::from_status(Some(404)), Refusal::NotFound);
        assert_eq!(Refusal::from_status(Some(400)), Refusal::Invalid);
        assert_eq!(Refusal::from_status(Some(429)), Refusal::Other, "limitation de débit : réessayer");
        assert_eq!(Refusal::from_status(Some(502)), Refusal::Other);
        assert_eq!(Refusal::from_status(None), Refusal::Other, "réseau");
        let text = |refusal| rules(true, Blocked::Refused(refusal)).for_discord();
        assert!(
            text(Refusal::Forbidden).starts_with("Discord a refusé de mettre à jour le panneau Règlement dans <#55>")
        );
        assert!(text(Refusal::Forbidden).contains("« Intégrer des liens »"));
        assert!(text(Refusal::NotFound).contains("introuvable (supprimé ?)"), "{}", text(Refusal::NotFound));
        assert!(text(Refusal::Invalid).contains("vérifie ses textes et son image"));
        assert!(text(Refusal::Other).contains("réessaie dans quelques minutes"));
    }
}
