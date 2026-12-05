//! Page publique du clan : vitrine facultative du site, lisible sans
//! connexion, désactivée par défaut. Un admin (`site.page_publique`) l'active
//! et la rédige depuis le site : nom, logo, texte, effectif et lien
//! « Postuler » (invitation sur le serveur, où la candidature se fait par
//! ticket). Chaque enregistrement est journalisé.
//!
//! La page ne montre jamais de donnée sensible : ni bases, ni cibles, ni notes,
//! ni serveur de jeu du cycle, ni identifiant de membre. L'effectif est un
//! simple nombre.

pub mod service;

/// Longueurs maximales de la saisie.
pub const NAME_MAX: usize = 60;
pub const TEXT_MAX: usize = 2000;
pub const URL_MAX: usize = 300;

/// Hôtes acceptés pour le logo : ceux d'où le site a le droit de charger une
/// image (politique de sécurité du contenu).
const LOGO_HOSTS: [&str; 2] = ["https://cdn.discordapp.com/", "https://media.discordapp.net/"];

/// Préfixes acceptés pour le lien « Postuler » : une invitation Discord.
const INVITE_PREFIXES: [&str; 3] =
    ["https://discord.gg/", "https://discord.com/invite/", "https://discordapp.com/invite/"];

/// Saisie de l'admin, telle que reçue.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub enabled: bool,
    pub name: String,
    pub logo_url: String,
    pub text: String,
    pub show_headcount: bool,
    pub apply_url: String,
}

/// Réglages vérifiés, prêts à enregistrer (`None` : champ vide).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub enabled: bool,
    pub name: Option<String>,
    pub logo_url: Option<String>,
    pub text: Option<String>,
    pub show_headcount: bool,
    pub apply_url: Option<String>,
}

/// Texte saisi sans espaces autour ; vide : `None`.
fn trimmed(raw: &str) -> Option<String> {
    Some(raw.trim().to_owned()).filter(|s| !s.is_empty())
}

/// Caractère invisible ou qui retourne l'affichage (contrôles, marques bidirectionnelles) ;
/// `multiline` : retours à la ligne et tabulations permis.
pub(crate) fn hidden_char(c: char, multiline: bool) -> bool {
    if multiline && matches!(c, '\n' | '\r' | '\t') {
        return false;
    }
    c.is_control() || matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

const HIDDEN: &str = "Retirez les caractères invisibles ou de contrôle (copiés avec le texte, par exemple).";

/// Adresse sans espace ni caractère de contrôle, avec un chemin après le préfixe.
pub(crate) fn url_with_prefix(url: &str, prefixes: &[&str]) -> bool {
    url.chars().count() <= URL_MAX
        && !url.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '<' | '>' | '\\'))
        && prefixes.iter().any(|p| url.strip_prefix(p).is_some_and(|rest| !rest.is_empty()))
}

impl Draft {
    /// Vérifie la saisie ; erreur : message affichable tel quel sur le site.
    pub fn check(&self) -> Result<Settings, String> {
        if self.name.chars().any(|c| hidden_char(c, false)) || self.text.chars().any(|c| hidden_char(c, true)) {
            return Err(HIDDEN.to_owned());
        }
        let name = trimmed(&self.name);
        if name.as_ref().is_some_and(|n| n.chars().count() > NAME_MAX) {
            return Err(format!("Le nom tient en {NAME_MAX} caractères au plus."));
        }
        let text = trimmed(&self.text);
        if text.as_ref().is_some_and(|t| t.chars().count() > TEXT_MAX) {
            return Err(format!("Le texte tient en {TEXT_MAX} caractères au plus."));
        }
        let logo_url = trimmed(&self.logo_url);
        if logo_url.as_ref().is_some_and(|u| !url_with_prefix(u, &LOGO_HOSTS)) {
            return Err("Le logo doit être une image hébergée par Discord (lien https://cdn.discordapp.com/… ou \
                        https://media.discordapp.net/…)."
                .to_owned());
        }
        let apply_url = trimmed(&self.apply_url);
        if apply_url.as_ref().is_some_and(|u| !url_with_prefix(u, &INVITE_PREFIXES)) {
            return Err("Le lien « Postuler » doit être une invitation Discord (https://discord.gg/…).".to_owned());
        }
        Ok(Settings { enabled: self.enabled, name, logo_url, text, show_headcount: self.show_headcount, apply_url })
    }
}

/// Effectif du clan : personnes qui ont un rang (Soldat, Lieutenant ou Lead),
/// d'après les rôles de chaque membre du serveur.
pub fn headcount<'a>(
    roles: &crate::modules::permissions::Roles,
    members: impl IntoIterator<Item = &'a [String]>,
) -> i64 {
    members.into_iter().filter(|held| roles.in_group(held)).count() as i64
}

/// Résumé pour le journal du staff.
pub fn summary(settings: &Settings) -> String {
    let state = if settings.enabled { "activée" } else { "désactivée" };
    let name = settings.name.as_deref().unwrap_or("nom du serveur");
    let apply = if settings.apply_url.is_some() { "avec" } else { "sans" };
    let headcount = if settings.show_headcount { "effectif affiché" } else { "effectif masqué" };
    format!("**page publique** {state} — « {name} », {headcount}, {apply} lien « Postuler »")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::permissions::Roles;

    fn draft() -> Draft {
        Draft {
            enabled: true,
            name: "  Les Robots  ".into(),
            logo_url: "https://cdn.discordapp.com/icons/1/abc.png".into(),
            text: "Clan francophone.\n\nOn recrute.".into(),
            show_headcount: true,
            apply_url: "https://discord.gg/robots".into(),
        }
    }

    #[test]
    fn a_complete_draft_is_trimmed_and_kept() {
        let settings = draft().check().unwrap();
        assert_eq!(settings.name.as_deref(), Some("Les Robots"));
        assert_eq!(settings.text.as_deref(), Some("Clan francophone.\n\nOn recrute."));
        assert_eq!(settings.apply_url.as_deref(), Some("https://discord.gg/robots"));
        assert!(settings.enabled && settings.show_headcount);
    }

    #[test]
    fn empty_fields_become_none() {
        let empty = Draft { name: "   ".into(), ..Draft::default() };
        assert_eq!(empty.check(), Ok(Settings::default()));
    }

    #[test]
    fn lengths_are_bounded() {
        assert!(Draft { name: "é".repeat(NAME_MAX), ..draft() }.check().is_ok());
        assert!(Draft { name: "é".repeat(NAME_MAX + 1), ..draft() }.check().unwrap_err().contains("nom"));
        assert!(Draft { text: "x".repeat(TEXT_MAX + 1), ..draft() }.check().unwrap_err().contains("texte"));
    }

    #[test]
    fn invisible_and_reversing_characters_are_refused() {
        // Contrôles bidirectionnels : un nom affiché à l'envers sur une page publique.
        assert!(Draft { name: "Robots\u{202E}stoboR".into(), ..draft() }.check().unwrap_err().contains("invisibles"));
        assert!(Draft { text: "Bonjour\u{0007}".into(), ..draft() }.check().is_err());
        assert!(Draft { name: "Ligne\nsuivante".into(), ..draft() }.check().is_err());
        // Retours à la ligne et tabulations restent permis dans le texte.
        assert!(Draft { text: "Un\n\n\tDeux\r\n".into(), ..draft() }.check().is_ok());
    }

    #[test]
    fn the_logo_comes_from_discord_only() {
        for bad in [
            "http://cdn.discordapp.com/a.png",
            "https://exemple.fr/logo.png",
            "https://cdn.discordapp.com/",
            "javascript:alert(1)",
            "https://cdn.discordapp.com/a b.png",
            "https://cdn.discordapp.com/a\".png",
        ] {
            assert!(Draft { logo_url: bad.into(), ..draft() }.check().is_err(), "{bad}");
        }
        let media = Draft { logo_url: "https://media.discordapp.net/attachments/1/2/logo.png".into(), ..draft() };
        assert!(media.check().is_ok());
    }

    #[test]
    fn the_apply_link_is_a_discord_invite() {
        for good in ["https://discord.gg/abc", "https://discord.com/invite/abc"] {
            assert!(Draft { apply_url: good.into(), ..draft() }.check().is_ok(), "{good}");
        }
        for bad in ["https://discord.gg/", "https://evil.example/discord.gg/abc", "discord.gg/abc"] {
            let error = Draft { apply_url: bad.into(), ..draft() }.check().unwrap_err();
            assert!(error.contains("invitation"), "{bad}");
        }
    }

    #[test]
    fn the_headcount_counts_ranked_members_only() {
        let roles = Roles { member: Some("1".into()), grade: Some("2".into()), lead: Some("3".into()) };
        let members: Vec<Vec<String>> =
            vec![vec!["1".into()], vec!["2".into(), "9".into()], vec!["3".into()], vec!["9".into()], vec![]];
        assert_eq!(headcount(&roles, members.iter().map(Vec::as_slice)), 3);
        assert_eq!(headcount(&Roles::default(), members.iter().map(Vec::as_slice)), 0);
    }

    #[test]
    fn the_summary_says_what_changed() {
        let settings = draft().check().unwrap();
        assert_eq!(
            summary(&settings),
            "**page publique** activée — « Les Robots », effectif affiché, avec lien « Postuler »"
        );
        assert_eq!(
            summary(&Settings::default()),
            "**page publique** désactivée — « nom du serveur », effectif masqué, sans lien « Postuler »"
        );
    }
}
