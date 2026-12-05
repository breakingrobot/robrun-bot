//! Annonce libre du staff (`/annonces publier`, page Annonces du site) : un
//! embed au nom du bot dans le salon choisi, sans mention qui pingue sauf
//! choix explicite.
//!
//! Ce fichier tient les règles pures (saisie, couleur, image, mention, droits
//! du bot dans le salon, rendu) ; la base, Discord et le site sont à côté.

pub mod commands;
pub mod publish;
pub mod service;

use crate::{discord::messages::Mentions, util::ids::encode_custom_id};
use twilight_model::{
    channel::message::Embed,
    guild::Permissions,
    id::{Id, marker::RoleMarker},
};
use twilight_util::builder::embed::{EmbedBuilder, ImageSource};

/// Titre de l'embed (limite Discord).
pub const TITLE_MAX: usize = 256;
/// Texte de l'annonce : limite d'un champ de formulaire Discord (la description
/// d'un embed en accepte 4096).
pub const TEXT_MAX: usize = 4000;
/// Titre et texte d'un embed, en octets : la limite de 6000 « caractères »
/// de Discord, telle que la bibliothèque du bot la vérifie avant l'envoi.
pub const EMBED_BYTES: usize = 6000;
/// Adresse de l'image.
pub const IMAGE_MAX: usize = 1000;
/// Couleur par défaut : le bleu Discord.
pub const DEFAULT_COLOR: u32 = 0x58_65_f2;
/// Couleurs proposées : clé saisie, libellé, valeur.
pub const COLORS: &[(&str, &str, u32)] = &[
    ("bleu", "Bleu", DEFAULT_COLOR),
    ("vert", "Vert", 0x57_f2_87),
    ("jaune", "Jaune", 0xfe_e7_5c),
    ("orange", "Orange", 0xe6_7e_22),
    ("rouge", "Rouge", 0xed_42_45),
    ("violet", "Violet", 0x9b_59_b6),
    ("rose", "Rose", 0xeb_45_9e),
    ("gris", "Gris", 0x95_a5_a6),
];

/// Action du formulaire Discord (`custom_id`).
pub const MODAL_ACTION: &str = "publier";
/// Champs du formulaire Discord.
pub const TITLE_FIELD: &str = "title";
pub const TEXT_FIELD: &str = "text";
pub const IMAGE_FIELD: &str = "image";

/// Couleur saisie : un nom de [`COLORS`] ou `#RRGGBB` ; vide : couleur par défaut.
pub fn parse_color(raw: &str) -> Result<u32, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(DEFAULT_COLOR);
    }
    let lower = raw.to_lowercase();
    if let Some((_, _, value)) = COLORS.iter().find(|(key, label, _)| *key == lower || label.to_lowercase() == lower) {
        return Ok(*value);
    }
    let hex = lower.strip_prefix('#').unwrap_or(&lower);
    if hex.len() == 6
        && hex.bytes().all(|b| b.is_ascii_hexdigit())
        && let Ok(value) = u32::from_str_radix(hex, 16)
    {
        return Ok(value);
    }
    let names = COLORS.iter().map(|(key, ..)| *key).collect::<Vec<_>>().join(", ");
    Err(format!("Couleur inconnue : choisis {names}, ou un code hexadécimal comme `#E67E22`."))
}

/// Code `#RRGGBB` d'une couleur.
pub fn color_hex(color: u32) -> String {
    format!("#{:06X}", color & 0xff_ff_ff)
}

/// Adresse d'image saisie : `https` seulement, sans espace ; vide : pas d'image.
pub fn parse_image(raw: &str) -> Result<Option<String>, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let invalid = "Image refusée : donne une adresse qui commence par `https://` (lien direct vers l'image).";
    let Some(rest) = raw.strip_prefix("https://") else { return Err(invalid.to_owned()) };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if host.is_empty() || raw.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"')) {
        return Err(invalid.to_owned());
    }
    if raw.chars().count() > IMAGE_MAX {
        return Err(format!("Image refusée : l'adresse tient en {IMAGE_MAX} caractères au plus."));
    }
    Ok(Some(raw.to_owned()))
}

/// Texte obligatoire, espaces de bord retirés, borné en caractères.
fn required(raw: &str, max: usize, what: &str) -> Result<String, String> {
    let text = raw.trim();
    if text.is_empty() {
        return Err(format!("{what} est obligatoire."));
    }
    if text.chars().count() > max {
        return Err(format!("{what} tient en {max} caractères au plus."));
    }
    Ok(text.to_owned())
}

/// Qui l'annonce pingue. Par défaut personne.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mention {
    #[default]
    None,
    Here,
    Everyone,
    Role(Id<RoleMarker>),
}

impl Mention {
    /// Choix saisi (`aucune`, `here`, `everyone`, `role`) et rôle éventuel.
    /// Le rôle @everyone (même identifiant que le serveur) vaut `everyone`.
    pub fn parse(kind: &str, role: Option<&str>, guild: &str) -> Result<Self, String> {
        let role = role.map(str::trim).filter(|r| !r.is_empty());
        let mention = match (kind.trim(), role) {
            ("" | "aucune", None) => Self::None,
            ("here", None) => Self::Here,
            ("everyone", None) => Self::Everyone,
            ("" | "role", Some(role)) => match role.parse::<Id<RoleMarker>>() {
                Ok(id) if id.to_string() == guild => Self::Everyone,
                Ok(id) => Self::Role(id),
                Err(_) => return Err("Rôle introuvable : choisis-le dans la liste.".to_owned()),
            },
            ("role", None) => return Err("Choisis le rôle à mentionner.".to_owned()),
            (_, Some(_)) => return Err("Choisis une seule mention : `mention:` ou `role:`, pas les deux.".to_owned()),
            _ => return Err("Mention inconnue : aucune, @here, @everyone ou un rôle.".to_owned()),
        };
        Ok(mention)
    }

    /// Code stocké en base et dans le `custom_id` : `aucune`, `here`,
    /// `everyone` ou l'identifiant du rôle.
    pub fn code(&self) -> String {
        match self {
            Self::None => "aucune".to_owned(),
            Self::Here => "here".to_owned(),
            Self::Everyone => "everyone".to_owned(),
            Self::Role(id) => id.to_string(),
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "aucune" => Some(Self::None),
            "here" => Some(Self::Here),
            "everyone" => Some(Self::Everyone),
            id => id.parse().ok().map(Self::Role),
        }
    }

    /// Texte du message qui porte la mention (un embed ne pingue pas).
    pub fn content(&self) -> Option<String> {
        match self {
            Self::None => None,
            Self::Here => Some("@here".to_owned()),
            Self::Everyone => Some("@everyone".to_owned()),
            Self::Role(id) => Some(format!("<@&{id}>")),
        }
    }

    /// Mentions autorisées : exactement celle choisie.
    pub fn allowed(&self) -> Mentions {
        match self {
            Self::None => Mentions::None,
            Self::Here | Self::Everyone => Mentions::Explicit { users: Vec::new(), roles: Vec::new(), everyone: true },
            Self::Role(id) => Mentions::Explicit { users: Vec::new(), roles: vec![*id], everyone: false },
        }
    }

    /// Pour le journal et les réponses (jamais pingé).
    pub fn label(&self) -> String {
        match self {
            Self::None => "sans mention".to_owned(),
            Self::Here => "mention @here".to_owned(),
            Self::Everyone => "mention @everyone".to_owned(),
            Self::Role(id) => format!("mention <@&{id}>"),
        }
    }
}

/// Salon inconnu, d'un autre serveur, ou que l'auteur ne voit pas : un seul
/// message, qui ne révèle rien des salons privés.
pub const NO_CHANNEL: &str =
    "Salon introuvable sur ce serveur : choisis un salon textuel ou d'annonces que le bot voit.";

/// Ce qui empêche l'auteur de publier dans un salon, d'après ses propres
/// permissions (`None` : introuvables, le salon n'est pas vérifiable). Il doit
/// voir le salon, et pouvoir lui-même pinguer la mention choisie ; écrire dans
/// le salon n'est pas exigé (c'est le bot qui publie).
pub fn author_problem(perms: Option<Permissions>, mention: &Mention, role_mentionable: bool) -> Option<&'static str> {
    let Some(perms) = perms else {
        return Some("Je ne retrouve pas tes droits dans ce salon pour l'instant : réessaie dans quelques minutes.");
    };
    if !perms.contains(Permissions::VIEW_CHANNEL) {
        return Some(NO_CHANNEL);
    }
    let mention_all = perms.contains(Permissions::MENTION_EVERYONE);
    match mention {
        Mention::Here | Mention::Everyone if !mention_all => {
            Some("Tu n'as pas le droit de mentionner @everyone dans ce salon : publie sans mention.")
        }
        Mention::Role(_) if !role_mentionable && !mention_all => {
            Some("Tu n'as pas le droit de mentionner ce rôle (non mentionnable) dans ce salon : publie sans mention.")
        }
        _ => None,
    }
}

/// Ce qui empêche le bot de publier l'annonce dans un salon, d'après ses
/// permissions dans ce salon et le rôle à mentionner.
pub fn channel_problem(perms: Permissions, mention: &Mention, role_mentionable: bool) -> Option<&'static str> {
    if !perms.contains(Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES) {
        return Some(
            "Le bot ne peut pas écrire dans ce salon : donne-lui « Voir le salon » et « Envoyer des messages » \
             dans les permissions du salon, ou choisis-en un autre.",
        );
    }
    if !perms.contains(Permissions::EMBED_LINKS) {
        return Some(
            "Le bot ne peut pas publier d'embed dans ce salon : donne-lui « Intégrer des liens » dans les \
             permissions du salon.",
        );
    }
    let mention_all = perms.contains(Permissions::MENTION_EVERYONE);
    match mention {
        Mention::Here | Mention::Everyone if !mention_all => Some(
            "Le bot n'a pas le droit de mentionner @everyone et @here dans ce salon : donne-lui « Mentionner \
             @everyone, @here et tous les rôles », ou publie sans mention.",
        ),
        Mention::Role(_) if !role_mentionable && !mention_all => Some(
            "Ce rôle n'est pas mentionnable : rends-le mentionnable (Paramètres du serveur › Rôles) ou donne au \
             bot « Mentionner @everyone, @here et tous les rôles ».",
        ),
        _ => None,
    }
}

/// Annonce validée, prête à publier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub title: String,
    pub text: String,
    pub color: u32,
    pub image: Option<String>,
    pub mention: Mention,
}

impl Draft {
    /// Valide la saisie (Discord ou site) : mêmes règles partout.
    pub fn parse(title: &str, text: &str, color: &str, image: &str, mention: Mention) -> Result<Self, String> {
        let title = required(title, TITLE_MAX, "Le titre")?;
        let text = required(text, TEXT_MAX, "Le texte")?;
        if title.len() + text.len() > EMBED_BYTES {
            return Err("L'annonce est trop longue pour Discord : raccourcis le texte (un émoji ou une lettre \
                        accentuée compte pour plusieurs caractères)."
                .to_owned());
        }
        Ok(Self { title, text, color: parse_color(color)?, image: parse_image(image)?, mention })
    }

    /// Embed publié au nom du bot.
    pub fn embed(&self) -> Embed {
        let mut embed = EmbedBuilder::new().title(&self.title).description(&self.text).color(self.color);
        if let Some(image) = self.image.as_deref().and_then(|url| ImageSource::url(url).ok()) {
            embed = embed.image(image);
        }
        embed.build()
    }

    /// Détail du journal : titre, salon, mention.
    pub fn journal(&self, channel: &str) -> String {
        format!("**{}** — <#{channel}> · {}", self.title, self.mention.label())
    }
}

/// `custom_id` du formulaire : salon, couleur et mention voyagent avec lui
/// (`annonces:publier:<salon>:<couleur>.<mention>`), l'image est un champ.
pub fn modal_id(channel: &str, color: u32, mention: &Mention) -> String {
    let payload = format!("{color:06x}.{}", mention.code());
    encode_custom_id(super::views::NAMESPACE, MODAL_ACTION, channel, Some(&payload))
}

/// Relit le `custom_id` du formulaire (fourni par le client : revalidé).
pub fn parse_modal_id(channel: &str, payload: Option<&str>) -> Option<(String, u32, Mention)> {
    channel.parse::<u64>().ok().filter(|id| *id > 0)?;
    let (color, mention) = payload?.split_once('.')?;
    let color = u32::from_str_radix(color, 16).ok().filter(|c| *c <= 0xff_ff_ff)?;
    Some((channel.to_owned(), color, Mention::from_code(mention)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::ids::decode_custom_id;

    #[test]
    fn a_color_is_a_name_or_a_hex_code() {
        assert_eq!(parse_color(""), Ok(DEFAULT_COLOR));
        assert_eq!(parse_color(" Rouge "), Ok(0xed_42_45));
        assert_eq!(parse_color("vert"), Ok(0x57_f2_87));
        assert_eq!(parse_color("#E67E22"), Ok(0xe6_7e_22));
        assert_eq!(parse_color("ff00aa"), Ok(0xff_00_aa));
        for wrong in ["#12345", "#GGGGGG", "fuchsia", "#1234567", "+12345"] {
            let error = parse_color(wrong).unwrap_err();
            assert!(error.contains("bleu, vert") && error.contains("#E67E22"), "{wrong} : {error}");
        }
        assert_eq!(color_hex(0xe6_7e_22), "#E67E22");
    }

    #[test]
    fn only_https_images_are_accepted() {
        assert_eq!(parse_image("  "), Ok(None));
        let url = "https://cdn.discordapp.com/attachments/1/2/patch.png?ex=1";
        assert_eq!(parse_image(&format!(" {url} ")), Ok(Some(url.to_owned())));
        for wrong in ["http://exemple.fr/a.png", "javascript:alert(1)", "https://", "https:///a.png", "https://a b.png"]
        {
            assert!(parse_image(wrong).unwrap_err().contains("https://"), "{wrong}");
        }
        assert!(parse_image(&format!("https://a.fr/{}", "x".repeat(IMAGE_MAX))).unwrap_err().contains("1000"));
    }

    #[test]
    fn a_draft_needs_a_title_and_a_text_within_discord_limits() {
        let draft = Draft::parse("  Op ce soir  ", " Rendez-vous à 21 h. ", "", "", Mention::None).unwrap();
        assert_eq!((draft.title.as_str(), draft.text.as_str()), ("Op ce soir", "Rendez-vous à 21 h."));
        assert_eq!((draft.color, draft.image), (DEFAULT_COLOR, None));
        assert_eq!(Draft::parse(" ", "x", "", "", Mention::None).unwrap_err(), "Le titre est obligatoire.");
        assert_eq!(Draft::parse("x", "\n", "", "", Mention::None).unwrap_err(), "Le texte est obligatoire.");
        assert!(Draft::parse(&"x".repeat(TITLE_MAX), &"x".repeat(TEXT_MAX), "", "", Mention::None).is_ok());
        // Discord compte en octets le total de l'embed : 4000 émojis ne passent pas.
        assert!(Draft::parse("x", &"🛡".repeat(TEXT_MAX), "", "", Mention::None).unwrap_err().contains("trop longue"));
        assert!(Draft::parse(&"é".repeat(TITLE_MAX), &"é".repeat(2700), "", "", Mention::None).is_ok());
        assert!(Draft::parse(&"x".repeat(257), "x", "", "", Mention::None).unwrap_err().contains("256"));
        assert!(Draft::parse("x", &"x".repeat(4001), "", "", Mention::None).unwrap_err().contains("4000"));
        assert!(Draft::parse("x", "x", "fuchsia", "", Mention::None).is_err());
        assert!(Draft::parse("x", "x", "", "ftp://a", Mention::None).is_err());
    }

    #[test]
    fn the_embed_fits_discord_at_the_longest() {
        let longest = |title: &str, text: &str| {
            let image = "https://cdn.discordapp.com/a.png";
            Draft::parse(title, text, "orange", image, Mention::Everyone).expect("annonce valide")
        };
        for draft in [longest(&"x".repeat(TITLE_MAX), &"x".repeat(TEXT_MAX)), longest("x", &"🛡".repeat(1499))] {
            twilight_validate::embed::embed(&draft.embed()).expect("embed valide");
        }
        let embed = longest("Op", "21 h").embed();
        twilight_validate::embed::embed(&embed).expect("embed valide");
        assert_eq!(embed.color, Some(0xe6_7e_22));
        assert_eq!(embed.image.map(|i| i.url).as_deref(), Some("https://cdn.discordapp.com/a.png"));
        assert_eq!(embed.author, None, "au nom du bot");
    }

    #[test]
    fn nobody_is_pinged_unless_chosen() {
        assert_eq!(Mention::parse("", None, "10"), Ok(Mention::None));
        assert_eq!(Mention::None.content(), None);
        assert!(matches!(Mention::None.allowed(), Mentions::None));
        let everyone = Mention::parse("everyone", None, "10").unwrap();
        assert_eq!(everyone.content().as_deref(), Some("@everyone"));
        assert!(matches!(everyone.allowed(), Mentions::Explicit { everyone: true, ref roles, .. } if roles.is_empty()));
        assert_eq!(Mention::parse("here", None, "10").unwrap().content().as_deref(), Some("@here"));
        let role = Mention::parse("role", Some("300"), "10").unwrap();
        assert_eq!(role.content().as_deref(), Some("<@&300>"));
        assert!(
            matches!(role.allowed(), Mentions::Explicit { everyone: false, ref roles, .. } if roles[0].get() == 300)
        );
        // Le rôle @everyone choisi dans la liste des rôles reste une mention @everyone.
        assert_eq!(Mention::parse("", Some("10"), "10"), Ok(Mention::Everyone));
        assert!(Mention::parse("here", Some("300"), "10").unwrap_err().contains("pas les deux"));
        assert!(Mention::parse("role", None, "10").is_err());
        assert!(Mention::parse("tous", None, "10").is_err());
        assert!(Mention::parse("role", Some("abc"), "10").is_err());
        for mention in [Mention::None, Mention::Here, Mention::Everyone, role] {
            assert_eq!(Mention::from_code(&mention.code()), Some(mention));
        }
    }

    #[test]
    fn the_bot_must_be_able_to_post_and_ping_in_the_channel() {
        let post = Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES | Permissions::EMBED_LINKS;
        assert_eq!(channel_problem(post, &Mention::None, false), None);
        assert!(
            channel_problem(Permissions::VIEW_CHANNEL, &Mention::None, false).unwrap().contains("Envoyer des messages")
        );
        let no_embed = Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES;
        assert!(channel_problem(no_embed, &Mention::None, false).unwrap().contains("Intégrer des liens"));
        assert!(channel_problem(post, &Mention::Everyone, false).unwrap().contains("@everyone"));
        assert_eq!(channel_problem(post | Permissions::MENTION_EVERYONE, &Mention::Here, false), None);
        let role = Mention::Role(Id::new(300));
        assert!(channel_problem(post, &role, false).unwrap().contains("mentionnable"));
        assert_eq!(channel_problem(post, &role, true), None);
        assert_eq!(channel_problem(post | Permissions::MENTION_EVERYONE, &role, false), None);
    }

    #[test]
    fn the_author_must_see_the_channel_and_hold_the_right_to_ping() {
        let sees = Permissions::VIEW_CHANNEL;
        assert_eq!(author_problem(Some(sees), &Mention::None, false), None, "écrire n'est pas exigé de l'auteur");
        // Salon privé : le même refus qu'un salon introuvable, rien n'est révélé.
        assert_eq!(author_problem(Some(Permissions::SEND_MESSAGES), &Mention::None, false), Some(NO_CHANNEL));
        let everyone = author_problem(Some(sees), &Mention::Everyone, false).unwrap();
        assert_eq!(everyone, "Tu n'as pas le droit de mentionner @everyone dans ce salon : publie sans mention.");
        assert_eq!(author_problem(Some(sees), &Mention::Here, false), Some(everyone));
        assert_eq!(author_problem(Some(sees | Permissions::MENTION_EVERYONE), &Mention::Everyone, false), None);
        let role = Mention::Role(Id::new(300));
        assert!(author_problem(Some(sees), &role, false).unwrap().contains("ce rôle"));
        assert_eq!(author_problem(Some(sees), &role, true), None, "rôle mentionnable : tout le monde peut");
        // Droits de l'auteur introuvables (absent du cache) : le salon n'est pas vérifiable.
        assert!(author_problem(None, &Mention::None, false).is_some());
        assert!(author_problem(None, &Mention::Everyone, false).is_some());
    }

    #[test]
    fn the_modal_carries_channel_color_and_mention_within_discord_limits() {
        let mention = Mention::Role(Id::new(1_234_567_890_123_456_789));
        let raw = modal_id("1234567890123456789", 0xe6_7e_22, &mention);
        assert!(raw.len() <= 100, "{raw}");
        let parsed = decode_custom_id(&raw).unwrap();
        assert_eq!((parsed.namespace, parsed.action), ("annonces", MODAL_ACTION));
        assert_eq!(
            parse_modal_id(parsed.id, parsed.payload),
            Some(("1234567890123456789".to_owned(), 0xe6_7e_22, mention))
        );
        assert_eq!(parse_modal_id("abc", Some("e67e22.aucune")), None);
        assert_eq!(parse_modal_id("12", Some("1000000.aucune")), None);
        assert_eq!(parse_modal_id("12", Some("e67e22.tous")), None);
        assert_eq!(parse_modal_id("12", None), None);
    }

    #[test]
    fn the_journal_names_title_channel_and_mention() {
        let draft = Draft::parse("Op ce soir", "21 h", "", "", Mention::Here).unwrap();
        assert_eq!(draft.journal("55"), "**Op ce soir** — <#55> · mention @here");
    }
}
