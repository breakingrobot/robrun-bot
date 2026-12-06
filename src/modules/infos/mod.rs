//! Panneaux d'information : trois messages permanents publiés et tenus à jour
//! par le bot, chacun dans son salon (`/config infos`).
//!
//! - **Règlement** : titre, texte, image, pied de page, bouton « J'accepte ».
//!   Le bouton est cliquable par toute personne présente sur le serveur (le
//!   règlement concerne tout le monde) : il pose le rôle d'acceptation s'il est
//!   réglé et sûr ([`accept_role_refusal`]), mais ne note la date que pour un
//!   membre du clan ([`decide_click`]).
//! - **Besoin d'aide ?** : ouvrir un ticket en écrivant au bot en privé.
//! - **Recrutement** : ouvert ou fermé, consignes pour candidater en privé.
//!
//! Les textes se modifient sans redéploiement, depuis le site ou par un
//! formulaire Discord (`infos.regler`) ; un champ vide reprend le texte par
//! défaut. Ce fichier tient les règles pures (textes par défaut, saisie) ; la
//! base, Discord et le site sont dans les sous-modules.

pub mod commands;
pub mod config;
pub mod interactions;
pub mod publish;
pub mod service;
pub mod views;

use crate::{discord::rights, modules::permissions::Roles};
use twilight_model::guild::Permissions;

/// Bornes de la saisie. Le texte tient dans un champ de formulaire Discord
/// (4000 caractères) et dans la description d'un embed (4096).
pub const TITLE_MAX: usize = 200;
pub const BODY_MAX: usize = 4000;
pub const FOOTER_MAX: usize = 300;
pub const IMAGE_MAX: usize = 300;

/// Pied du règlement par défaut.
pub const DEFAULT_FOOTER: &str = "En restant sur le serveur, tu acceptes ce règlement.";

/// Un des trois panneaux.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Reglement,
    Aide,
    Recrutement,
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::Reglement, Self::Aide, Self::Recrutement];

    /// Code stocké en base et passé dans les adresses du site.
    pub fn code(self) -> &'static str {
        match self {
            Self::Reglement => "reglement",
            Self::Aide => "aide",
            Self::Recrutement => "recrutement",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.code() == code.trim())
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Reglement => "Règlement",
            Self::Aide => "Besoin d'aide",
            Self::Recrutement => "Recrutement",
        }
    }

    /// Le panneau dans une phrase : « le panneau Règlement ».
    pub fn what(self) -> String {
        format!("le panneau {}", self.label())
    }

    /// Titre par défaut (pour le recrutement : recrutement ouvert).
    pub fn default_title(self) -> &'static str {
        match self {
            Self::Reglement => "📜 Règlement du serveur",
            Self::Aide => "🎫 Besoin d'aide ?",
            Self::Recrutement => "📝 Le clan recrute !",
        }
    }

    /// Texte par défaut : rien de propre à un clan.
    pub fn default_body(self) -> &'static str {
        match self {
            Self::Reglement => {
                "1. Respecte tout le monde : ni insulte, ni harcèlement, ni discrimination.\n\
                 2. Pas de spam, de publicité ni de contenu choquant.\n\
                 3. Pas de triche ni d'exploitation de bug.\n\
                 4. Les décisions du staff s'appliquent ; pour en discuter, ouvre un ticket."
            }
            Self::Aide => {
                "Une question, un souci avec un membre, une suggestion ? Envoie un **message privé au bot** : un \
                 ticket s'ouvre et le staff te répond en privé, par le bot."
            }
            Self::Recrutement => {
                "Pour candidater, envoie un **message privé au bot** avec :\n\
                 • ton pseudo et ton profil Steam\n\
                 • ton âge\n\
                 • ton temps de jeu\n\
                 • tes disponibilités"
            }
        }
    }

    /// Pied de page par défaut (seul le règlement en a un).
    pub fn default_footer(self) -> Option<&'static str> {
        match self {
            Self::Reglement => Some(DEFAULT_FOOTER),
            Self::Aide | Self::Recrutement => None,
        }
    }
}

/// Saisie reçue (formulaire Discord ou site), telle quelle.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub title: String,
    pub body: String,
    pub image_url: String,
    pub footer: String,
    /// Recrutement ouvert (ignoré pour les autres panneaux).
    pub open: bool,
}

/// Textes vérifiés, prêts à enregistrer (`None` : texte par défaut).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Texts {
    pub title: Option<String>,
    pub body: Option<String>,
    pub image_url: Option<String>,
    pub footer: Option<String>,
    pub open: bool,
}

impl Default for Texts {
    fn default() -> Self {
        Self { title: None, body: None, image_url: None, footer: None, open: true }
    }
}

/// Caractère invisible ou qui retourne l'affichage ; `multiline` : retours à
/// la ligne et tabulations permis.
fn hidden_char(c: char, multiline: bool) -> bool {
    if multiline && matches!(c, '\n' | '\r' | '\t') {
        return false;
    }
    c.is_control() || matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// Texte saisi sans espaces autour ; vide : `None`.
fn trimmed(raw: &str) -> Option<String> {
    Some(raw.trim().to_owned()).filter(|s| !s.is_empty())
}

/// Image : un lien https, sans espace ni caractère qui casserait l'adresse.
fn image_ok(url: &str) -> bool {
    url.chars().count() <= IMAGE_MAX
        && !url.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '<' | '>' | '\\'))
        && url.strip_prefix("https://").is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/'))
}

impl Draft {
    /// Vérifie la saisie ; erreur : message affichable tel quel (Discord et site).
    pub fn check(&self) -> Result<Texts, String> {
        if [&self.title, &self.footer, &self.image_url].iter().any(|t| t.chars().any(|c| hidden_char(c, false)))
            || self.body.chars().any(|c| hidden_char(c, true))
        {
            return Err(
                "Retire les caractères invisibles ou de contrôle (copiés avec le texte, par exemple).".to_owned()
            );
        }
        let bounded = |value: &str, max: usize, what: &str| match trimmed(value) {
            Some(text) if text.chars().count() > max => Err(format!("{what} tient en {max} caractères au plus.")),
            other => Ok(other),
        };
        let title = bounded(&self.title, TITLE_MAX, "Le titre")?;
        let body = bounded(&self.body, BODY_MAX, "Le texte")?;
        let footer = bounded(&self.footer, FOOTER_MAX, "Le pied de page")?;
        let image_url = trimmed(&self.image_url);
        if image_url.as_deref().is_some_and(|url| !image_ok(url)) {
            return Err(format!("L'image est un lien https:// vers une image ({IMAGE_MAX} caractères au plus)."));
        }
        Ok(Texts { title, body, image_url, footer, open: self.open })
    }
}

/// Permissions qu'un rôle d'acceptation ne doit jamais donner : le bouton est
/// public, ce rôle ne doit ouvrir ni la modération ni l'administration.
pub(crate) const DANGEROUS: Permissions = Permissions::ADMINISTRATOR
    .union(Permissions::MANAGE_GUILD)
    .union(Permissions::MANAGE_ROLES)
    .union(Permissions::MANAGE_CHANNELS)
    .union(Permissions::MANAGE_WEBHOOKS)
    .union(Permissions::KICK_MEMBERS)
    .union(Permissions::BAN_MEMBERS)
    .union(Permissions::MODERATE_MEMBERS)
    .union(Permissions::MANAGE_MESSAGES)
    .union(Permissions::MENTION_EVERYONE)
    .union(Permissions::MANAGE_NICKNAMES)
    .union(Permissions::MANAGE_THREADS)
    .union(Permissions::MANAGE_EVENTS)
    .union(Permissions::MANAGE_GUILD_EXPRESSIONS)
    .union(Permissions::MUTE_MEMBERS)
    .union(Permissions::DEAFEN_MEMBERS)
    .union(Permissions::MOVE_MEMBERS)
    .union(Permissions::VIEW_AUDIT_LOG);

/// Ce que le serveur dit d'un rôle (cache du bot).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoleFacts {
    pub managed: bool,
    pub permissions: Permissions,
}

/// Refus d'un rôle d'acceptation : @everyone (`guild` : son identifiant), rôle
/// introuvable (`facts` absent) ou géré par une intégration, rôle d'un rang ou
/// rôle Modo (le bouton public contournerait la candidature), rôle qui donne une
/// permission de modération ou d'administration. Vérifié au réglage et à
/// chaque clic : un rôle peut devenir dangereux après coup.
pub fn accept_role_refusal(
    role: &str,
    guild: &str,
    ranks: &Roles,
    modo: Option<&str>,
    facts: Option<RoleFacts>,
) -> Option<String> {
    if role == guild {
        return Some("@everyone ne peut pas être le rôle d'acceptation : choisis un rôle à part.".to_owned());
    }
    let Some(facts) = facts else {
        return Some("Rôle d'acceptation introuvable (supprimé ?) : choisis-en un autre.".to_owned());
    };
    if facts.managed {
        return Some("Ce rôle est géré par une intégration : choisis un rôle à part.".to_owned());
    }
    let staff = [&ranks.member, &ranks.grade, &ranks.lead].into_iter().any(|r| r.as_deref() == Some(role));
    if staff || modo == Some(role) {
        return Some(
            "Ce rôle est celui d'un rang du clan ou des Modos : le bouton public contournerait la candidature. Crée un \
             rôle à part, puis `/config infos role_acceptation:@…`."
                .to_owned(),
        );
    }
    facts.permissions.intersects(DANGEROUS).then(|| {
        "Ce rôle donne des permissions de modération ou d'administration (gérer, expulser, bannir, mentionner \
         @everyone…) : retire-les-lui ou choisis un rôle sans permission particulière."
            .to_owned()
    })
}

/// Rôle d'acceptation au moment d'un clic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcceptRole<'a> {
    NotSet,
    /// Réglé, mais refusé par [`accept_role_refusal`].
    Unsafe,
    /// `held` : la personne l'a déjà d'après le cache.
    Safe {
        id: &'a str,
        held: bool,
    },
}

/// Ce que fait le rôle au clic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleStep<'a> {
    None,
    Give(&'a str),
    AlreadyHeld(&'a str),
    Unsafe,
}

/// Décision d'un clic sur « J'accepte ».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Click<'a> {
    /// Noter la date : seulement pour un membre du clan (rien au nom de quelqu'un d'extérieur).
    pub record: bool,
    pub role: RoleStep<'a>,
}

/// Le rôle sûr est posé pour tout le monde (choix voulu : le règlement concerne
/// tout le serveur) ; la date n'est notée que pour un membre du clan.
pub fn decide_click(member: bool, role: AcceptRole<'_>) -> Click<'_> {
    let role = match role {
        AcceptRole::NotSet => RoleStep::None,
        AcceptRole::Unsafe => RoleStep::Unsafe,
        AcceptRole::Safe { id, held: true } => RoleStep::AlreadyHeld(id),
        AcceptRole::Safe { id, held: false } => RoleStep::Give(id),
    };
    Click { record: member, role }
}

/// Ce qui empêche le bot de publier le panneau `kind` dans `channel`, d'après
/// ses droits dans ce salon (`None` : inconnus, Discord tranchera). `update` :
/// un message est déjà publié ; [`messages::upsert`](crate::discord::messages::upsert)
/// l'édite, ce qui ne demande pas d'écrire de nouveau dans le salon.
pub fn publish_problem(
    kind: Kind,
    channel: rights::Channel,
    granted: Option<Permissions>,
    update: bool,
) -> Option<rights::Problem> {
    let needed = if update { rights::UPDATE_EMBED } else { rights::POST_EMBED };
    let blocked = rights::blocked(granted, needed)?;
    Some(rights::Problem { what: kind.what(), channel, update, blocked })
}

impl Texts {
    /// Un texte identique à celui par défaut est oublié : le formulaire Discord
    /// est prérempli avec les textes par défaut, les enregistrer tels quels ne
    /// les fige pas.
    pub fn without_defaults(mut self, kind: Kind) -> Self {
        self.title = self.title.filter(|t| t != kind.default_title());
        self.body = self.body.filter(|b| b != kind.default_body());
        self.footer = self.footer.filter(|f| Some(f.as_str()) != kind.default_footer());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft() -> Draft {
        Draft {
            title: "  Règles  ".into(),
            body: "1. Respect.\n\n2. Pas de triche.\t".into(),
            image_url: " https://cdn.example.org/regles.png ".into(),
            footer: "".into(),
            open: true,
        }
    }

    #[test]
    fn kinds_round_trip_and_have_defaults_without_any_clan_name() {
        for kind in Kind::ALL {
            assert_eq!(Kind::from_code(kind.code()), Some(kind));
            assert!(!kind.default_title().is_empty() && !kind.default_body().is_empty());
        }
        assert_eq!(Kind::from_code("autre"), None);
        assert_eq!(Kind::Reglement.default_footer(), Some("En restant sur le serveur, tu acceptes ce règlement."));
        assert_eq!(Kind::Aide.default_title(), "🎫 Besoin d'aide ?");
        assert_eq!(Kind::Recrutement.default_title(), "📝 Le clan recrute !");
        let consignes = Kind::Recrutement.default_body();
        for asked in ["pseudo", "Steam", "âge", "temps de jeu", "disponibilités"] {
            assert!(consignes.contains(asked), "{asked}");
        }
    }

    #[test]
    fn a_draft_is_trimmed_and_empty_fields_fall_back_to_defaults() {
        let texts = draft().check().unwrap();
        assert_eq!(texts.title.as_deref(), Some("Règles"));
        assert_eq!(texts.body.as_deref(), Some("1. Respect.\n\n2. Pas de triche."));
        assert_eq!(texts.image_url.as_deref(), Some("https://cdn.example.org/regles.png"));
        assert_eq!(texts.footer, None);
        let empty = Draft { open: true, ..Draft::default() };
        assert_eq!(empty.check(), Ok(Texts::default()));
    }

    #[test]
    fn each_field_is_bounded() {
        assert!(Draft { body: "é".repeat(BODY_MAX), ..draft() }.check().is_ok(), "4000 caractères, accents compris");
        assert!(Draft { body: "x".repeat(BODY_MAX + 1), ..draft() }.check().unwrap_err().contains("texte"));
        assert!(Draft { title: "x".repeat(TITLE_MAX + 1), ..draft() }.check().unwrap_err().contains("titre"));
        assert!(Draft { footer: "x".repeat(FOOTER_MAX + 1), ..draft() }.check().unwrap_err().contains("pied"));
    }

    #[test]
    fn invisible_characters_and_odd_images_are_refused() {
        assert!(Draft { title: "Règles\u{202E}".into(), ..draft() }.check().unwrap_err().contains("invisibles"));
        assert!(Draft { title: "Deux\nlignes".into(), ..draft() }.check().is_err());
        assert!(Draft { body: "Bip\u{0007}".into(), ..draft() }.check().is_err());
        for bad in ["http://x.org/a.png", "https://", "https:///a.png", "javascript:alert(1)", "https://x.org/a b.png"]
        {
            assert!(Draft { image_url: bad.into(), ..draft() }.check().unwrap_err().contains("https"), "{bad}");
        }
    }

    #[test]
    fn texts_left_as_the_defaults_stay_defaults() {
        let kind = Kind::Reglement;
        let as_shown = Texts {
            title: Some(kind.default_title().to_owned()),
            body: Some(kind.default_body().to_owned()),
            footer: Some(DEFAULT_FOOTER.to_owned()),
            ..Texts::default()
        };
        assert_eq!(as_shown.without_defaults(kind), Texts::default());
        let changed = Texts { title: Some("Règles".into()), ..Texts::default() };
        assert_eq!(changed.clone().without_defaults(kind), changed);
    }

    fn ranks() -> Roles {
        Roles { member: Some("100".into()), grade: Some("200".into()), lead: Some("300".into()) }
    }

    fn plain() -> Option<RoleFacts> {
        Some(RoleFacts { managed: false, permissions: Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES })
    }

    #[test]
    fn a_harmless_role_is_accepted_as_the_acceptance_role() {
        assert_eq!(accept_role_refusal("500", "10", &ranks(), Some("800"), plain()), None);
    }

    #[test]
    fn the_acceptance_role_never_bypasses_the_application_or_the_staff() {
        let refused =
            |role: &str, facts: Option<RoleFacts>| accept_role_refusal(role, "10", &ranks(), Some("800"), facts);
        assert!(refused("10", plain()).unwrap().contains("@everyone"));
        assert!(refused("500", Some(RoleFacts { managed: true, ..plain().unwrap() })).unwrap().contains("intégration"));
        for rank in ["100", "200", "300", "800"] {
            assert!(refused(rank, plain()).unwrap().contains("candidature"), "{rank}");
        }
        assert!(refused("500", None).unwrap().contains("introuvable"));
        for permission in [
            Permissions::ADMINISTRATOR,
            Permissions::MANAGE_GUILD,
            Permissions::MANAGE_ROLES,
            Permissions::MANAGE_CHANNELS,
            Permissions::MANAGE_WEBHOOKS,
            Permissions::KICK_MEMBERS,
            Permissions::BAN_MEMBERS,
            Permissions::MODERATE_MEMBERS,
            Permissions::MANAGE_MESSAGES,
            Permissions::MENTION_EVERYONE,
            Permissions::MANAGE_NICKNAMES,
            Permissions::VIEW_AUDIT_LOG,
        ] {
            let facts = Some(RoleFacts { managed: false, permissions: Permissions::VIEW_CHANNEL | permission });
            assert!(refused("500", facts).unwrap().contains("permissions"), "{permission:?}");
        }
    }

    #[test]
    fn a_panel_the_bot_cannot_post_in_names_the_missing_right() {
        // Bug du 6 décembre 2026 : catégorie qui refuse « Envoyer des messages », sans exception pour le bot.
        let channel = || rights::Channel { id: "55".into(), name: Some("règlement".into()) };
        let denied = Permissions::VIEW_CHANNEL | Permissions::EMBED_LINKS;
        let first = publish_problem(Kind::Reglement, channel(), Some(denied), false).expect("premier envoi bloqué");
        assert_eq!(
            first.for_discord(),
            "Je ne peux pas publier le panneau Règlement dans <#55> : il me manque « Envoyer des messages ». Donne ce \
             droit à mon rôle dans le salon ou sa catégorie."
        );
        assert_eq!(publish_problem(Kind::Reglement, channel(), Some(denied | Permissions::SEND_MESSAGES), false), None);
        // Déjà publié : le message est édité, Discord ne redemande pas d'écrire dans le salon.
        assert_eq!(publish_problem(Kind::Reglement, channel(), Some(denied), true), None);
        let blind = publish_problem(Kind::Aide, channel(), Some(Permissions::VIEW_CHANNEL), true).unwrap();
        assert!(blind.for_discord().starts_with("Je ne peux pas mettre à jour le panneau Besoin d'aide"));
        assert_eq!(blind.blocked, rights::Blocked::Missing(vec!["Intégrer des liens"]));
        assert_eq!(publish_problem(Kind::Recrutement, channel(), None, false), None, "droits inconnus");
    }

    #[test]
    fn a_click_records_only_for_clan_members_and_gives_only_a_safe_role() {
        // Hors du clan : rôle posé s'il est sûr, rien d'écrit.
        let outsider = decide_click(false, AcceptRole::Safe { id: "500", held: false });
        assert_eq!(outsider, Click { record: false, role: RoleStep::Give("500") });
        assert_eq!(decide_click(true, AcceptRole::NotSet), Click { record: true, role: RoleStep::None });
        // Déjà détenu (d'après le cache) : pas de nouvel appel à Discord.
        let held = decide_click(true, AcceptRole::Safe { id: "500", held: true });
        assert_eq!(held.role, RoleStep::AlreadyHeld("500"));
        // Devenu dangereux après coup : jamais posé.
        assert_eq!(decide_click(false, AcceptRole::Unsafe).role, RoleStep::Unsafe);
        assert!(decide_click(true, AcceptRole::Unsafe).record, "un membre reste noté");
    }
}
