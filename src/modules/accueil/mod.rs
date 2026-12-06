//! Accueil : message de bienvenue à chaque arrivée sur le serveur, message de
//! départ à chaque départ. Concerne tout le monde, clan ou non ; rien n'est
//! enregistré au nom de l'arrivant ni du partant.
//!
//! Ce fichier tient les règles pures (mise en forme, saisie) ; la base,
//! Discord et le site sont dans les sous-modules.

pub mod burst;
pub mod commands;
pub mod events;
pub mod service;

use crate::discord::{
    messages::{Mentions, Outgoing},
    rights::{self, PostCheck, Problem},
};
use crate::modules::{
    status::{ModuleStatus, module, optional, optional_ref, required, required_ref},
    status_lot1::Probe,
};
use crate::{
    discord::embed::{EmbedBuilder, footer},
    util::{
        format::{field, mention, truncate},
        time::{DbTime, format_date_label},
    },
};
use twilight_model::channel::message::{Embed, MessageFlags};
use twilight_util::builder::embed::ImageSource;

/// Limites Discord d'un embed (unités UTF-16).
const TITLE_LIMIT: usize = 256;
const DESCRIPTION_LIMIT: usize = 4096;
const FOOTER_LIMIT: usize = 2048;
/// Couleur des messages d'accueil (vert Discord).
const COLOR: u32 = 0x57f287;

/// Longueurs maximales de la saisie.
pub const TEXT_MAX: usize = 1000;
pub const URL_MAX: usize = 300;

/// Texte d'introduction quand le serveur n'en a pas réglé : neutre, valable pour tout serveur.
pub const DEFAULT_TEXT: &str =
    "Ravi de te voir parmi nous ! Installe-toi, jette un œil aux salons du serveur et n'hésite pas à dire bonjour.";

/// Réglages de l'accueil d'un serveur.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub channel_id: Option<String>,
    pub text: Option<String>,
    pub image_url: Option<String>,
    pub rules_channel_id: Option<String>,
    pub apply_channel_id: Option<String>,
    pub general_channel_id: Option<String>,
    pub leave_channel_id: Option<String>,
    pub leave_enabled: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            channel_id: None,
            text: None,
            image_url: None,
            rules_channel_id: None,
            apply_channel_id: None,
            general_channel_id: None,
            leave_channel_id: None,
            leave_enabled: true,
        }
    }
}

/// La personne qui arrive.
#[derive(Clone, Debug)]
pub struct Newcomer {
    pub user_id: String,
    /// Compte de bot : ni accueilli ni salué au départ.
    pub bot: bool,
    pub name: String,
    pub avatar_url: String,
}

/// Le serveur au moment de l'arrivée.
#[derive(Clone, Debug)]
pub struct Place {
    pub guild_name: String,
    /// Membres du serveur, arrivant compris ; `None` : inconnu.
    pub member_count: Option<u64>,
    pub now: DbTime,
}

/// Saisie de l'admin (site, ou réglages actuels modifiés par `/config accueil`) ;
/// champ vide : non réglé.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub channel_id: String,
    pub text: String,
    pub image_url: String,
    pub rules_channel_id: String,
    pub apply_channel_id: String,
    pub general_channel_id: String,
    pub leave_channel_id: String,
    pub leave_enabled: bool,
}

impl From<&Settings> for Draft {
    fn from(settings: &Settings) -> Self {
        let text = |value: &Option<String>| value.clone().unwrap_or_default();
        Self {
            channel_id: text(&settings.channel_id),
            text: text(&settings.text),
            image_url: text(&settings.image_url),
            rules_channel_id: text(&settings.rules_channel_id),
            apply_channel_id: text(&settings.apply_channel_id),
            general_channel_id: text(&settings.general_channel_id),
            leave_channel_id: text(&settings.leave_channel_id),
            leave_enabled: settings.leave_enabled,
        }
    }
}

/// Texte saisi sans espaces autour ; vide : `None`.
fn trimmed(raw: &str) -> Option<String> {
    Some(raw.trim().to_owned()).filter(|s| !s.is_empty())
}

/// Identifiant de salon : des chiffres seulement ; vide : non réglé.
fn channel(raw: &str) -> Result<Option<String>, String> {
    match trimmed(raw) {
        Some(id) if !id.chars().all(|c| c.is_ascii_digit()) || id.parse::<u64>().is_err() => {
            Err(format!("Salon invalide : {}. Choisis un salon du serveur.", truncate(&id, 40)))
        }
        id => Ok(id),
    }
}

/// Lien `https://` lisible, avec un hôte, sans caractère qui casserait le message.
/// L'hôte doit être écrit : l'analyseur d'URL tolère `https:///a.png` (hôte `a.png`).
fn https_url(raw: &str) -> bool {
    crate::modules::page_publique::url_with_prefix(raw, &["https://"])
        && !raw["https://".len()..].starts_with(['/', '\\', '?', '#'])
        && reqwest::Url::parse(raw)
            .is_ok_and(|url| url.scheme() == "https" && url.host_str().is_some_and(|h| !h.is_empty()))
}

impl Draft {
    /// Vérifie la saisie ; erreur : message affichable tel quel.
    pub fn check(&self) -> Result<Settings, String> {
        use crate::modules::page_publique::hidden_char;
        if self.text.chars().any(|c| hidden_char(c, true)) {
            return Err(
                "Retire les caractères invisibles ou de contrôle du texte (copiés avec lui, par exemple).".into()
            );
        }
        let text = trimmed(&self.text);
        if text.as_ref().is_some_and(|t| t.chars().count() > TEXT_MAX) {
            return Err(format!("Le texte d'accueil tient en {TEXT_MAX} caractères au plus."));
        }
        let image_url = trimmed(&self.image_url);
        if image_url.as_ref().is_some_and(|u| u.chars().count() > URL_MAX || !https_url(u)) {
            return Err(format!("L'image doit être un lien https://… vers une image ({URL_MAX} caractères au plus)."));
        }
        Ok(Settings {
            channel_id: channel(&self.channel_id)?,
            text,
            image_url,
            rules_channel_id: channel(&self.rules_channel_id)?,
            apply_channel_id: channel(&self.apply_channel_id)?,
            general_channel_id: channel(&self.general_channel_id)?,
            leave_channel_id: channel(&self.leave_channel_id)?,
            leave_enabled: self.leave_enabled,
        })
    }
}

/// Réglage que `/config accueil retirer:` efface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clear {
    /// Plus de message de bienvenue (les autres réglages restent).
    Welcome,
    Text,
    Image,
    Rules,
    Apply,
    General,
    Leave,
}

/// Changement demandé par `/config accueil` : `None` laisse le réglage tel quel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Patch {
    pub channel: Option<String>,
    pub text: Option<String>,
    pub image: Option<String>,
    pub rules: Option<String>,
    pub apply: Option<String>,
    pub general: Option<String>,
    pub leave_channel: Option<String>,
    pub leave_enabled: Option<bool>,
    pub clear: Option<Clear>,
}

impl Patch {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Réglages après le changement, vérifiés comme une saisie du site.
    pub fn apply(&self, current: &Settings) -> Result<Settings, String> {
        let mut draft = Draft::from(current);
        let targets: [(Clear, &Option<String>, &mut String, &str); 7] = [
            (Clear::Welcome, &self.channel, &mut draft.channel_id, "salon"),
            (Clear::Text, &self.text, &mut draft.text, "texte"),
            (Clear::Image, &self.image, &mut draft.image_url, "image"),
            (Clear::Rules, &self.rules, &mut draft.rules_channel_id, "reglement"),
            (Clear::Apply, &self.apply, &mut draft.apply_channel_id, "candidatures"),
            (Clear::General, &self.general, &mut draft.general_channel_id, "general"),
            (Clear::Leave, &self.leave_channel, &mut draft.leave_channel_id, "salon_depart"),
        ];
        for (clear, value, slot, option) in targets {
            match (value, self.clear == Some(clear)) {
                (Some(_), true) => return Err(format!("Choisis : `{option}:` ou `retirer:`, pas les deux.")),
                (Some(value), false) => value.clone_into(slot),
                (None, true) => slot.clear(),
                (None, false) => {}
            }
        }
        if let Some(enabled) = self.leave_enabled {
            draft.leave_enabled = enabled;
        }
        draft.check()
    }
}

/// Résumé pour le journal du staff.
pub fn summary(settings: &Settings) -> String {
    let welcome = match &settings.channel_id {
        Some(channel) => {
            let text = if settings.text.is_some() { "texte personnalisé" } else { "texte par défaut" };
            let image = if settings.image_url.is_some() { "avec image" } else { "sans image" };
            let mut parts = vec![format!("bienvenue dans <#{channel}> ({text}, {image})")];
            parts.extend(links(settings).into_iter().map(|link| format!("{} <#{}>", link.name, link.channel)));
            parts.join(", ")
        }
        None => "pas de message de bienvenue".to_owned(),
    };
    let leave = match goodbye_channel(settings) {
        Some(channel) => format!("départs dans <#{channel}>"),
        None if !settings.leave_enabled => "départs désactivés".to_owned(),
        None => "départs : aucun salon".to_owned(),
    };
    format!("**accueil** — {welcome} ; {leave}")
}

/// État du module pour `/config etat` et le site. `post` : ce qui empêche le
/// bot de publier un message dans un salon ([`rights::check`]).
pub fn status(settings: &Settings, channel: Probe, post: PostCheck) -> ModuleStatus {
    let cited = |label: &str, id: &Option<String>, option: &str| {
        optional_ref(
            label,
            channel(id.as_deref()),
            "Non cité dans le message.",
            &format!("/config accueil {option}:#…"),
        )
    };
    // Salon présent, mais le bot ne peut pas y écrire : le droit se donne dans le salon, rien à taper.
    let blocked = |label: &str, id: &str, what: &str, needed| {
        post(what, id, needed).map(|problem| required(label, false, Some(problem.short()), ""))
    };
    let welcome = channel(settings.channel_id.as_deref());
    let leave_only = settings.channel_id.is_none() && goodbye_channel(settings).is_some();
    let welcome_check = match (&welcome, settings.channel_id.as_deref()) {
        (Some(Ok(())), Some(id)) => blocked("Salon d'accueil", id, "le message de bienvenue", rights::POST_EMBED),
        _ => None,
    };
    let mut checks = vec![
        // Départs seuls : le message de bienvenue devient facultatif.
        match welcome_check {
            Some(check) => check,
            None if leave_only => {
                optional_ref("Salon d'accueil", welcome, "Aucun message de bienvenue.", "/config accueil salon:#…")
            }
            None => required_ref("Salon d'accueil", welcome, "Aucun message de bienvenue.", "/config accueil salon:#…"),
        },
        cited("Salon du règlement", &settings.rules_channel_id, "reglement"),
        cited("Salon des candidatures", &settings.apply_channel_id, "candidatures"),
        cited("Salon de discussion", &settings.general_channel_id, "general"),
    ];
    checks.push(if settings.leave_enabled {
        let leave = channel(settings.leave_channel_id.as_deref());
        // Sans salon à part, les départs vont dans le salon d'accueil, déjà vérifié.
        let leave_check = match (&leave, settings.leave_channel_id.as_deref()) {
            (Some(Ok(())), Some(id)) => blocked("Salon des départs", id, "le message de départ", rights::POST_TEXT),
            _ => None,
        };
        leave_check.unwrap_or_else(|| {
            optional_ref(
                "Salon des départs",
                leave,
                "Les départs vont dans le salon d'accueil.",
                "/config accueil salon_depart:#…",
            )
        })
    } else {
        optional("Messages de départ", false, "Désactivés.", "/config accueil depart:true")
    });
    let used = settings.channel_id.is_some() || goodbye_channel(settings).is_some();
    module("accueil", "Accueil", used, checks)
}

/// Ce qui empêchera le bot de publier les messages réglés (bienvenue, départ),
/// pour le dire dès le réglage. Départs dans le salon d'accueil : un seul constat.
pub fn post_problems(settings: &Settings, post: PostCheck) -> Vec<Problem> {
    let welcome = settings.channel_id.as_deref();
    let mut problems: Vec<Problem> =
        welcome.and_then(|id| post("le message de bienvenue", id, rights::POST_EMBED)).into_iter().collect();
    if let Some(id) = goodbye_channel(settings)
        && !(Some(id) == welcome && !problems.is_empty())
    {
        problems.extend(post("le message de départ", id, rights::POST_TEXT));
    }
    problems
}

/// Pseudo cité tel quel : formatage Markdown et syntaxe des mentions (`<@…>`,
/// `@everyone`) neutralisés, caractères invisibles ou qui retournent le texte retirés.
pub fn escape(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars().filter(|&c| !crate::modules::page_publique::hidden_char(c, false)) {
        if matches!(c, '\\' | '*' | '_' | '`' | '~' | '|' | '[' | ']' | '<' | '@') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Rang en toutes lettres : « 1er », « 2e », « 12e ».
pub fn ordinal(n: u64) -> String {
    if n == 1 { "1er".to_owned() } else { format!("{n}e") }
}

/// Message de bienvenue : titre, mention, serveur, texte d'introduction,
/// salons utiles, rang du membre, avatar, image et pied daté (heure de Paris).
pub fn welcome_embed(settings: &Settings, newcomer: &Newcomer, place: &Place) -> Embed {
    let guild = escape(&place.guild_name);
    let mut description = format!(
        "{}, bienvenue sur **{guild}** !\n\n{}",
        mention(&newcomer.user_id),
        settings.text.as_deref().unwrap_or(DEFAULT_TEXT)
    );
    if let Some(count) = place.member_count {
        description.push_str(&format!("\n\nTu es le **{}** membre 🎉", ordinal(count)));
    }
    let mut builder = EmbedBuilder::new()
        .title(truncate(&format!("👋 Bienvenue {} !", escape(&newcomer.name)), TITLE_LIMIT))
        .color(COLOR)
        .description(truncate(&description, DESCRIPTION_LIMIT));
    for link in links(settings) {
        builder = builder.field(field(link.label, format!("<#{}>", link.channel), true));
    }
    if let Ok(avatar) = ImageSource::url(&newcomer.avatar_url) {
        builder = builder.thumbnail(avatar);
    }
    if let Some(image) = settings.image_url.as_deref().and_then(|url| ImageSource::url(url).ok()) {
        builder = builder.image(image);
    }
    let mut foot = vec![place.guild_name.clone()];
    if let Some(count) = place.member_count {
        foot.push(format!("Membre n°{count}"));
    }
    foot.push(format_date_label(place.now));
    builder.footer(footer(truncate(&foot.join(" · "), FOOTER_LIMIT))).build()
}

/// Message de départ, sans mention : la personne n'est plus là.
pub fn goodbye_text(name: &str) -> String {
    truncate(&format!("👋 **{}** a quitté le serveur.", escape(name)), crate::util::format::MESSAGE_LIMIT)
}

/// Message de bienvenue complet : la mention de l'arrivant (seul ping permis)
/// et l'embed ; `None` pour un bot.
pub fn welcome_message(settings: &Settings, newcomer: &Newcomer, place: &Place) -> Option<Outgoing> {
    if newcomer.bot {
        return None;
    }
    let user_id = newcomer.user_id.parse().ok()?;
    let message = Outgoing {
        content: Some(mention(&newcomer.user_id)),
        embeds: vec![welcome_embed(settings, newcomer, place)],
        ..Outgoing::default()
    };
    Some(message.with_mentions(Mentions::Explicit { users: vec![user_id], roles: Vec::new(), everyone: false }))
}

/// Message de départ complet, sans aucune mention ni aperçu de lien ; `None` pour un bot.
pub fn goodbye_message(name: &str, bot: bool) -> Option<Outgoing> {
    (!bot).then(|| Outgoing { flags: Some(MessageFlags::SUPPRESS_EMBEDS), ..Outgoing::text(goodbye_text(name)) })
}

/// Salon du message de départ : le sien, à défaut celui de bienvenue ; `None` : pas de message.
pub fn goodbye_channel(settings: &Settings) -> Option<&str> {
    if !settings.leave_enabled {
        return None;
    }
    settings.leave_channel_id.as_deref().or(settings.channel_id.as_deref())
}

/// Salon cité dans le message de bienvenue.
struct Link<'a> {
    /// Titre du champ de l'embed.
    label: &'static str,
    /// Nom pour le journal.
    name: &'static str,
    channel: &'a str,
}

/// Salons cités dans le message de bienvenue, dans l'ordre d'affichage.
fn links(settings: &Settings) -> Vec<Link<'_>> {
    [
        ("📜 Règlement", "règlement", settings.rules_channel_id.as_deref()),
        ("📝 Candidatures", "candidatures", settings.apply_channel_id.as_deref()),
        ("💬 Discussion", "discussion", settings.general_channel_id.as_deref()),
    ]
    .into_iter()
    .filter_map(|(label, name, channel)| channel.map(|channel| Link { label, name, channel }))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{modules::status::Status, util::time::paris};
    use twilight_model::guild::Permissions;

    fn newcomer() -> Newcomer {
        Newcomer {
            user_id: "42".into(),
            bot: false,
            name: "Elodie".into(),
            avatar_url: "https://cdn.discordapp.com/avatars/42/abc.png".into(),
        }
    }

    fn place() -> Place {
        Place { guild_name: "Les Robots".into(), member_count: Some(12), now: paris(2026, 12, 5, 21, 7, 0) }
    }

    #[test]
    fn the_welcome_greets_mentions_and_counts_the_newcomer() {
        let settings = Settings { channel_id: Some("1".into()), ..Settings::default() };
        let embed = welcome_embed(&settings, &newcomer(), &place());
        assert_eq!(embed.title.as_deref(), Some("👋 Bienvenue Elodie !"));
        let description = embed.description.unwrap();
        assert!(description.starts_with("<@42>, bienvenue sur **Les Robots** !"), "{description}");
        assert!(description.contains(DEFAULT_TEXT), "texte neutre par défaut : {description}");
        assert!(description.ends_with("Tu es le **12e** membre 🎉"), "{description}");
        assert_eq!(embed.thumbnail.map(|t| t.url).as_deref(), Some("https://cdn.discordapp.com/avatars/42/abc.png"));
        assert!(embed.image.is_none(), "pas d'image réglée");
        assert!(embed.fields.is_empty(), "aucun salon réglé : aucun lien");
        assert_eq!(embed.footer.map(|f| f.text).as_deref(), Some("Les Robots · Membre n°12 · 05/12/2026 21:07"));
    }

    #[test]
    fn the_configured_channels_image_and_text_show_up_within_discord_limits() {
        let settings = Settings {
            channel_id: Some("1".into()),
            text: Some("Lis le règlement avant tout.".into()),
            image_url: Some("https://exemple.fr/banniere.gif".into()),
            rules_channel_id: Some("2".into()),
            general_channel_id: Some("4".into()),
            ..Settings::default()
        };
        let embed = welcome_embed(&settings, &newcomer(), &place());
        let fields: Vec<(&str, &str)> = embed.fields.iter().map(|f| (f.name.as_str(), f.value.as_str())).collect();
        assert_eq!(fields, [("📜 Règlement", "<#2>"), ("💬 Discussion", "<#4>")], "candidatures non réglé : absent");
        assert!(embed.description.as_deref().unwrap().contains("Lis le règlement avant tout."));
        assert!(!embed.description.as_deref().unwrap().contains(DEFAULT_TEXT));
        assert_eq!(embed.image.map(|i| i.url).as_deref(), Some("https://exemple.fr/banniere.gif"));

        // Texte au maximum, pseudo et serveur à rallonge : l'embed reste valide pour Discord.
        let long = Settings { text: Some("é".repeat(TEXT_MAX)), apply_channel_id: Some("3".into()), ..settings };
        let newcomer = Newcomer { name: "*".repeat(300), ..newcomer() };
        let place = Place { guild_name: "_".repeat(100), member_count: Some(123_456), ..place() };
        let embed = welcome_embed(&long, &newcomer, &place);
        twilight_validate::embed::embed(&embed).expect("embed accepté par Discord");
        assert!(crate::util::format::len16(embed.title.as_deref().unwrap()) <= 256);
        assert_eq!(embed.fields.len(), 3);
    }

    #[test]
    fn the_rank_reads_in_french_and_is_left_out_when_unknown() {
        let settings = Settings::default();
        let first = welcome_embed(&settings, &newcomer(), &Place { member_count: Some(1), ..place() });
        assert!(first.description.unwrap().ends_with("Tu es le **1er** membre 🎉"));
        let unknown = welcome_embed(&settings, &newcomer(), &Place { member_count: None, ..place() });
        assert!(!unknown.description.unwrap().contains("Tu es le"));
        assert_eq!(unknown.footer.map(|f| f.text).as_deref(), Some("Les Robots · 05/12/2026 21:07"));
    }

    #[test]
    fn names_cannot_inject_formatting() {
        let newcomer = Newcomer { name: "**Gros**_titre_".into(), ..newcomer() };
        let embed = welcome_embed(&Settings::default(), &newcomer, &place());
        assert_eq!(embed.title.as_deref(), Some("👋 Bienvenue \\*\\*Gros\\*\\*\\_titre\\_ !"));
    }

    #[test]
    fn the_goodbye_goes_to_its_channel_or_the_welcome_one_unless_disabled() {
        assert_eq!(goodbye_text("Bruno_du*93"), "👋 **Bruno\\_du\\*93** a quitté le serveur.");
        let welcome_only = Settings { channel_id: Some("1".into()), ..Settings::default() };
        assert_eq!(goodbye_channel(&welcome_only), Some("1"), "à défaut, le salon d'accueil");
        let both = Settings { leave_channel_id: Some("5".into()), ..welcome_only.clone() };
        assert_eq!(goodbye_channel(&both), Some("5"));
        let leave_only = Settings { leave_channel_id: Some("5".into()), ..Settings::default() };
        assert_eq!(goodbye_channel(&leave_only), Some("5"), "départs sans message de bienvenue");
        assert_eq!(goodbye_channel(&Settings { leave_enabled: false, ..both }), None, "désactivé");
        assert_eq!(goodbye_channel(&Settings::default()), None, "rien de réglé");
    }

    fn draft() -> Draft {
        Draft {
            channel_id: "1".into(),
            text: "  Bienvenue chez nous.\n\nPrésente-toi !  ".into(),
            image_url: " https://cdn.discordapp.com/attachments/1/2/banniere.png ".into(),
            rules_channel_id: "2".into(),
            leave_enabled: true,
            ..Draft::default()
        }
    }

    #[test]
    fn a_draft_is_trimmed_and_empty_fields_fall_back_to_defaults() {
        let settings = draft().check().unwrap();
        assert_eq!(settings.text.as_deref(), Some("Bienvenue chez nous.\n\nPrésente-toi !"));
        assert_eq!(settings.image_url.as_deref(), Some("https://cdn.discordapp.com/attachments/1/2/banniere.png"));
        assert_eq!((settings.channel_id.as_deref(), settings.rules_channel_id.as_deref()), (Some("1"), Some("2")));
        assert_eq!(settings.general_channel_id, None);
        let empty = Draft { leave_enabled: true, ..Draft::default() };
        assert_eq!(empty.check(), Ok(Settings::default()));
        assert_eq!(Draft::from(&settings).check(), Ok(settings), "aller-retour sans perte");
    }

    #[test]
    fn a_draft_with_a_bad_text_link_or_channel_is_refused() {
        assert!(Draft { text: "é".repeat(TEXT_MAX), ..draft() }.check().is_ok());
        assert!(Draft { text: "x".repeat(TEXT_MAX + 1), ..draft() }.check().unwrap_err().contains("1000"));
        assert!(Draft { text: "Salut\u{202E}".into(), ..draft() }.check().unwrap_err().contains("invisibles"));
        for bad in ["http://exemple.fr/a.png", "javascript:alert(1)", "https://", "https://a b.png"] {
            let error = Draft { image_url: bad.into(), ..draft() }.check().unwrap_err();
            assert!(error.contains("https"), "{bad} : {error}");
        }
        assert!(Draft { general_channel_id: "#general".into(), ..draft() }.check().unwrap_err().contains("Salon"));
    }

    #[test]
    fn a_discord_patch_changes_only_what_it_names() {
        let current = draft().check().unwrap();
        let patch = Patch { general: Some("4".into()), leave_enabled: Some(false), ..Patch::default() };
        let next = patch.apply(&current).unwrap();
        assert_eq!(next, Settings { general_channel_id: Some("4".into()), leave_enabled: false, ..current.clone() });

        let reset = Patch { clear: Some(Clear::Text), ..Patch::default() }.apply(&current).unwrap();
        assert_eq!(reset.text, None, "retour au texte par défaut");
        let stopped = Patch { clear: Some(Clear::Welcome), ..Patch::default() }.apply(&current).unwrap();
        assert_eq!((stopped.channel_id, stopped.rules_channel_id), (None, Some("2".into())), "le reste est gardé");

        let both =
            Patch { image: Some("https://exemple.fr/a.png".into()), clear: Some(Clear::Image), ..Patch::default() };
        assert!(both.apply(&current).unwrap_err().contains("pas les deux"));
        let bad = Patch { image: Some("ftp://exemple.fr/a.png".into()), ..Patch::default() };
        assert!(bad.apply(&current).is_err());
        assert!(Patch::default().is_empty() && !patch.is_empty());
    }

    fn fine(_: &str, _: &str, _: Permissions) -> Option<Problem> {
        None
    }

    /// Le bot n'a pas « Envoyer des messages » dans le salon `channel` (nommé « salon-<id> »).
    fn mute(what: &str, channel: &str) -> Option<Problem> {
        Some(Problem {
            what: what.to_owned(),
            channel: rights::Channel { id: channel.to_owned(), name: Some(format!("salon-{channel}")) },
            update: false,
            blocked: rights::Blocked::Missing(vec!["Envoyer des messages"]),
        })
    }

    #[test]
    fn a_channel_the_bot_cannot_post_in_fails_the_status() {
        let probe = |id: Option<&str>| id.map(|_| Ok(()));
        // Le bot n'écrit pas dans le salon 1 ; dans le salon 5, il écrit mais n'intègre pas de liens.
        let post = |what: &str, channel: &str, needed: Permissions| match channel {
            "1" => mute(what, channel),
            "5" if needed.contains(Permissions::EMBED_LINKS) => mute(what, channel),
            _ => None,
        };
        let welcome = Settings { channel_id: Some("1".into()), ..Settings::default() };
        let state = status(&welcome, &probe, &post);
        assert_eq!(state.status, Status::Incomplete);
        assert_eq!(
            (state.checks[0].ok, state.checks[0].detail.as_deref()),
            (false, Some("il me manque « Envoyer des messages » dans #salon-1"))
        );
        // Départs dans le salon 5 : un message texte, l'embed n'y est pas demandé.
        let leave =
            Settings { channel_id: Some("6".into()), leave_channel_id: Some("5".into()), ..Settings::default() };
        assert_eq!(status(&leave, &probe, &post).status, Status::Ok);
        let blocked = Settings { leave_channel_id: Some("1".into()), ..leave };
        let check = status(&blocked, &probe, &post).checks.into_iter().last().unwrap();
        assert_eq!(
            (check.ok, check.detail.as_deref()),
            (false, Some("il me manque « Envoyer des messages » dans #salon-1"))
        );
        // Départs désactivés : leur salon n'est pas vérifié.
        assert_eq!(status(&Settings { leave_enabled: false, ..blocked }, &probe, &post).status, Status::Ok);
    }

    #[test]
    fn the_settings_reply_names_each_message_the_bot_cannot_post() {
        let post = |what: &str, channel: &str, needed: Permissions| {
            (channel == "1" || needed.contains(Permissions::EMBED_LINKS) && channel == "5")
                .then(|| mute(what, channel))
                .flatten()
        };
        let named = |settings: &Settings| -> Vec<String> {
            post_problems(settings, &post).iter().map(|p| format!("{} dans {}", p.what, p.channel.id)).collect()
        };
        let both = Settings { channel_id: Some("1".into()), ..Settings::default() };
        assert_eq!(named(&both), ["le message de bienvenue dans 1"], "un seul constat par salon");
        let apart =
            Settings { leave_channel_id: Some("1".into()), channel_id: Some("5".into()), ..Settings::default() };
        assert_eq!(named(&apart), ["le message de bienvenue dans 5", "le message de départ dans 1"]);
        let fine = Settings { channel_id: Some("2".into()), leave_channel_id: Some("5".into()), ..Settings::default() };
        assert!(named(&fine).is_empty(), "départs en texte : l'embed n'est pas demandé");
        assert!(post_problems(&Settings::default(), &post).is_empty());
    }

    #[test]
    fn the_status_wants_the_welcome_channel_and_flags_deleted_ones() {
        let probe = |id: Option<&str>| id.map(|id| if id == "9" { Err(format!("{id} introuvable")) } else { Ok(()) });
        let fresh = status(&Settings::default(), &probe, &fine);
        assert_eq!(fresh.status, Status::Off);
        assert_eq!(fresh.checks[0].fix.as_deref(), Some("/config accueil salon:#…"), "salon manquant");
        let ready = draft().check().unwrap();
        assert_eq!(status(&ready, &probe, &fine).status, Status::Ok);
        let deleted = Settings { rules_channel_id: Some("9".into()), ..ready.clone() };
        assert_eq!(status(&deleted, &probe, &fine).status, Status::Incomplete, "salon cité puis supprimé");
        let quiet = Settings { leave_enabled: false, ..ready };
        let leave = status(&quiet, &probe, &fine).checks.into_iter().last().unwrap();
        assert_eq!((leave.ok, leave.fix.as_deref()), (true, Some("/config accueil depart:true")));
    }

    #[test]
    fn the_journal_summary_says_what_is_set() {
        let settings = Settings { leave_channel_id: Some("5".into()), ..draft().check().unwrap() };
        assert_eq!(
            summary(&settings),
            "**accueil** — bienvenue dans <#1> (texte personnalisé, avec image), règlement <#2> ; départs dans <#5>"
        );
        assert_eq!(
            summary(&Settings { leave_enabled: false, ..Settings::default() }),
            "**accueil** — pas de message de bienvenue ; départs désactivés"
        );
        assert_eq!(summary(&Settings::default()), "**accueil** — pas de message de bienvenue ; départs : aucun salon");
        let general_only =
            Settings { channel_id: Some("1".into()), general_channel_id: Some("4".into()), ..Settings::default() };
        assert!(
            summary(&general_only).contains("(texte par défaut, sans image), discussion <#4> ;"),
            "{}",
            summary(&general_only)
        );
    }

    #[test]
    fn a_departing_name_cannot_ping_link_or_reverse_the_text() {
        assert_eq!(
            goodbye_text("<@&1> @everyone https://x.y\u{202E}"),
            "👋 **\\<\\@&1> \\@everyone https://x.y** a quitté le serveur."
        );
    }

    #[test]
    fn only_the_newcomer_may_be_pinged_and_bots_get_no_message() {
        let message = welcome_message(&Settings::default(), &newcomer(), &place()).expect("message de bienvenue");
        assert_eq!(message.content.as_deref(), Some("<@42>"));
        assert_eq!(message.embeds.len(), 1);
        let allowed = message.mentions.to_allowed();
        assert_eq!(allowed.users, [twilight_model::id::Id::new(42)]);
        assert!(allowed.parse.is_empty() && allowed.roles.is_empty() && !allowed.replied_user);

        let goodbye = goodbye_message("Bruno", false).expect("message de départ");
        let allowed = goodbye.mentions.to_allowed();
        assert!(allowed.parse.is_empty() && allowed.users.is_empty() && allowed.roles.is_empty());
        assert_eq!(goodbye.flags, Some(MessageFlags::SUPPRESS_EMBEDS));
        assert_eq!(goodbye.content.as_deref(), Some("👋 **Bruno** a quitté le serveur."));

        let robot = Newcomer { bot: true, ..newcomer() };
        assert!(welcome_message(&Settings::default(), &robot, &place()).is_none());
        assert!(goodbye_message("Robot", true).is_none());
    }

    #[test]
    fn the_module_is_in_use_with_departures_only() {
        let probe = |id: Option<&str>| id.map(|_| Ok(()));
        let leave_only = Settings { leave_channel_id: Some("5".into()), ..Settings::default() };
        let state = status(&leave_only, &probe, &fine);
        assert_eq!(state.status, Status::Ok, "départs sans message de bienvenue : en service");
        assert!(state.checks[0].ok && state.checks[0].fix.is_some(), "bienvenue facultative, commande indiquée");
        let muted = Settings { leave_enabled: false, ..leave_only };
        assert_eq!(status(&muted, &probe, &fine).status, Status::Off);
    }

    #[test]
    fn the_image_link_must_parse_with_an_https_host() {
        for bad in ["https:///a.png", "https://:443/a.png", "https://exemple.fr:99999/a.png", "https://[::1/a.png"] {
            assert!(Draft { image_url: bad.into(), ..draft() }.check().is_err(), "{bad}");
        }
        let good = Draft { image_url: "https://i.exemple.fr/bannière.png?v=2".into(), ..draft() };
        assert!(good.check().is_ok());
    }
}
