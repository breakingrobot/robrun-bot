//! Cibles de raid : bases adverses repérées sur le serveur de jeu du cycle.
//! Un membre remplit un formulaire guidé à partir de ses captures ; chaque
//! cible a sa fiche dans un forum, un statut (repérée, planifiée, raidée,
//! vide), un vote d'intérêt, et peut être convertie en op de raid. Au wipe,
//! les cibles du cycle sont closes et restent dans la galerie du site.
//!
//! Ce fichier tient les règles pures (saisie, captures, statut, droits) ; la
//! base, Discord et le site sont dans les sous-modules.

pub mod actions;
pub mod commands;
pub mod config;
pub mod cron;
pub mod interactions;
pub mod publish;
pub mod service;
pub mod views;

use crate::modules::{
    cycle::{normalize_server_id, service::Cycle},
    raid::{COLONIES, colony_range, districts},
};

/// Nom d'une cible (titre de sa fiche) : 60 caractères au plus.
pub const NAME_MAX: usize = 60;
/// Clan supposé occuper la base (tag ou nom).
pub const CLAN_MAX: usize = 60;
/// Notes libres : défenses vues, accès, horaires.
pub const NOTES_MAX: usize = 1000;

/// Ce qui a été saisi pour une cible (formulaire Discord ou site).
#[derive(Clone, Copy, Debug, Default)]
pub struct Form<'a> {
    pub name: &'a str,
    /// District (« Fall Rock T2 », ou le nom avec `tier` à part) ; `None` en correction : inchangé.
    pub district: Option<&'a str>,
    pub tier: Option<i64>,
    pub colony: Option<i64>,
    pub clan: &'a str,
    pub notes: &'a str,
}

/// Cible prête à enregistrer (le district reste à trouver dans le référentiel du serveur).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Details {
    pub name: String,
    /// `None` : district inchangé (correction).
    pub district: Option<districts::Input>,
    pub colony: i64,
    pub clan: Option<String>,
    pub notes: Option<String>,
}

pub const TIER_WITHOUT_DISTRICT: &str = "Donne le district avec son niveau ; pour corriger le niveau d'un district connu, un Lead utilise `/raid district`.";

/// Texte facultatif : vide devient `None`, trop long est refusé.
fn optional(raw: &str, max: usize, too_long: &str) -> Result<Option<String>, String> {
    let value = raw.trim();
    if value.chars().count() > max {
        return Err(too_long.to_owned());
    }
    Ok((!value.is_empty()).then(|| value.to_owned()))
}

/// Vérifie la saisie d'une cible.
pub fn parse_form(form: &Form<'_>) -> Result<Details, String> {
    let name = form.name.trim();
    if name.is_empty() || name.chars().count() > NAME_MAX {
        return Err(format!("Donne un nom à la cible ({NAME_MAX} caractères au plus)."));
    }
    let district = match form.district {
        Some(raw) => Some(districts::parse(raw, form.tier)?),
        None if form.tier.is_some() => return Err(TIER_WITHOUT_DISTRICT.to_owned()),
        None => None,
    };
    let Some(colony) = form.colony.filter(|c| (1..=COLONIES).contains(c)) else { return Err(colony_range()) };
    Ok(Details {
        name: name.to_owned(),
        district,
        colony,
        clan: optional(form.clan, CLAN_MAX, &format!("Le clan tient en {CLAN_MAX} caractères."))?,
        notes: optional(form.notes, NOTES_MAX, &format!("Les notes tiennent en {NOTES_MAX} caractères."))?,
    })
}

/// Captures par cible : au moins une (le formulaire part d'elles), quatre au plus.
pub const MIN_CAPTURES: usize = 1;
pub const MAX_CAPTURES: usize = 4;
/// Taille d'une capture : 5 Mo au plus (gardée en base, renvoyée sur Discord).
pub const MAX_CAPTURE_BYTES: u64 = 5 * 1024 * 1024;

/// Formats acceptés : type MIME et extension.
const IMAGE_KINDS: [(&str, &[&str]); 4] =
    [("image/png", &["png"]), ("image/jpeg", &["jpg", "jpeg"]), ("image/webp", &["webp"]), ("image/gif", &["gif"])];

/// Fichier envoyé, avant lecture de son contenu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Upload {
    pub file_name: String,
    /// Type annoncé ; absent : déduit de l'extension.
    pub content_type: Option<String>,
    pub size: u64,
}

/// Type MIME d'une image acceptée, d'après le type annoncé ou l'extension.
pub fn image_kind(upload: &Upload) -> Option<&'static str> {
    let announced = upload.content_type.as_deref().map(|kind| kind.split(';').next().unwrap_or(kind).trim());
    let extension = upload.file_name.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase());
    IMAGE_KINDS.iter().find_map(|(kind, extensions)| {
        let matches = match announced {
            Some(announced) => announced.eq_ignore_ascii_case(kind),
            None => extension.as_deref().is_some_and(|ext| extensions.contains(&ext)),
        };
        matches.then_some(*kind)
    })
}

/// Vérifie les captures d'une cible ; renvoie le type MIME de chacune.
pub fn check_captures(uploads: &[Upload]) -> Result<Vec<&'static str>, String> {
    if uploads.len() < MIN_CAPTURES {
        return Err("Ajoute au moins une capture de la cible.".to_owned());
    }
    if uploads.len() > MAX_CAPTURES {
        return Err(format!("{MAX_CAPTURES} captures au plus par cible."));
    }
    uploads
        .iter()
        .map(|upload| {
            let kind = image_kind(upload)
                .ok_or_else(|| format!("« {} » n'est pas une image (PNG, JPEG, WebP ou GIF).", upload.file_name))?;
            if upload.size > MAX_CAPTURE_BYTES {
                return Err(format!(
                    "« {} » dépasse {} Mo : réduis-la ou recadre-la.",
                    upload.file_name,
                    MAX_CAPTURE_BYTES / (1024 * 1024)
                ));
            }
            Ok(kind)
        })
        .collect()
}

/// Nom de fichier d'une capture renvoyée sur Discord : `capture-2.webp`.
pub fn capture_name(position: usize, content_type: &str) -> String {
    let extension = IMAGE_KINDS
        .iter()
        .find(|(kind, _)| *kind == content_type)
        .and_then(|(_, extensions)| extensions.first())
        .unwrap_or(&"png");
    format!("capture-{position}.{extension}")
}

/// Statut d'une cible.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    Reperee,
    Planifiee,
    Raidee,
    Vide,
}

impl Status {
    pub const ALL: [Self; 4] = [Self::Reperee, Self::Planifiee, Self::Raidee, Self::Vide];

    pub fn code(self) -> &'static str {
        match self {
            Self::Reperee => "REPEREE",
            Self::Planifiee => "PLANIFIEE",
            Self::Raidee => "RAIDEE",
            Self::Vide => "VIDE",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.code().eq_ignore_ascii_case(code.trim()))
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Reperee => "Repérée",
            Self::Planifiee => "Planifiée",
            Self::Raidee => "Raidée",
            Self::Vide => "Vide",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Self::Reperee => "🔎",
            Self::Planifiee => "📅",
            Self::Raidee => "💥",
            Self::Vide => "🕳️",
        }
    }
}

/// Titre du fil de la fiche dans le forum (100 caractères au plus) : nom,
/// emplacement court (« Fall Rock T2 C12 ») ; un cadenas une fois la cible
/// close au wipe. Pas de statut : Discord limite les renommages d'un fil (deux
/// par dix minutes), le statut reste dans la fiche.
pub fn thread_title(name: &str, short_place: &str, closed: bool) -> String {
    let lock = if closed { "🔒 " } else { "" };
    let title = format!("{lock}{name} · {short_place}");
    crate::util::format::truncate(&title, 100)
}

/// Titre de l'op créée à partir d'une cible (60 caractères, comme toute op).
pub fn op_title(name: &str) -> String {
    format!("Raid · {name}").chars().take(crate::modules::ops::actions::TITLE_MAX).collect()
}

pub const NO_CYCLE: &str =
    "Aucun cycle en cours : une cible se repère sur le serveur de jeu du cycle (un Lead le déclare avec `/cycle`).";

/// Cycle d'une nouvelle cible parmi les cycles en cours. `raw` : identifiant
/// du cycle ou serveur de jeu, nécessaire quand plusieurs sont en cours.
pub fn pick_cycle(cycles: &[Cycle], raw: Option<&str>) -> Result<String, String> {
    match raw.map(str::trim).filter(|r| !r.is_empty()) {
        Some(raw) => {
            let server = normalize_server_id(raw);
            cycles
                .iter()
                .find(|c| c.id == raw || server.as_deref() == Some(c.server_id.as_str()))
                .map(|c| c.id.clone())
                .ok_or_else(|| "Ce serveur de jeu n'est pas suivi : choisis-le dans la liste proposée.".to_owned())
        }
        None => match cycles {
            [] => Err(NO_CYCLE.to_owned()),
            [only] => Ok(only.id.clone()),
            _ => Err("Plusieurs serveurs de jeu sont en cours : précise celui de la cible.".to_owned()),
        },
    }
}

/// Sort de la fiche d'une nouvelle cible dans le forum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Posted {
    /// Fiche ouverte : lien vers son fil.
    Card(String),
    /// Aucun forum de cibles réglé.
    NoForum,
    /// Le forum est réglé mais Discord a refusé la fiche (droits du bot, forum supprimé…).
    Failed { forum: String },
}

pub const NOT_EDITOR: &str =
    "Seuls l'auteur de la fiche et le staff (`cible.gerer`) la modifient : propose tes infos dans le fil.";
pub const CLOSED: &str = "Cette cible est close (wipe) : elle reste consultable dans la galerie du site.";

/// Anti-abus : cibles qu'une personne repère en une heure (chacune garde
/// jusqu'à quatre captures en base et ouvre une fiche dans le forum).
pub const SPOTS_PER_HOUR: i64 = 10;

/// `spotted` : cibles repérées par la personne depuis une heure.
pub fn may_spot(spotted: i64) -> Result<(), String> {
    if spotted < SPOTS_PER_HOUR {
        return Ok(());
    }
    Err(format!(
        "Tu as déjà repéré {spotted} cibles en une heure : attends un peu avant la suivante, ou complète une fiche \
         existante dans son fil."
    ))
}

/// Modifier une cible (saisie, statut) : son auteur ou le staff, tant qu'elle
/// n'est pas close au wipe.
pub fn may_edit(user: &str, author: &str, manager: bool, closed: bool) -> Result<(), &'static str> {
    if closed {
        return Err(CLOSED);
    }
    if manager || user == author { Ok(()) } else { Err(NOT_EDITOR) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::cycle::service::WipeSource;

    #[test]
    fn statuses_round_trip_through_their_code() {
        for status in Status::ALL {
            assert_eq!(Status::from_code(status.code()), Some(status));
        }
        assert_eq!(Status::from_code(" planifiee "), Some(Status::Planifiee));
        assert_eq!(Status::from_code("perdue"), None);
        assert_eq!(Status::Reperee.label(), "Repérée");
    }

    fn form<'a>(name: &'a str, district: Option<&'a str>, colony: Option<i64>) -> Form<'a> {
        Form { name, district, tier: None, colony, clan: "", notes: "" }
    }

    #[test]
    fn a_target_has_a_name_and_a_place_the_rest_is_optional() {
        let full = Form {
            clan: " [KRA] ",
            notes: "  Fusibles +3 côté nord  ",
            ..form(" Entrepôt ", Some(" Fall Rock T2 "), Some(12))
        };
        let details = parse_form(&full).unwrap();
        assert_eq!(details.name, "Entrepôt");
        assert_eq!(details.district, Some(districts::Input { name: "Fall Rock".to_owned(), tier: Some(2) }));
        assert_eq!(details.colony, 12);
        assert_eq!((details.clan.as_deref(), details.notes.as_deref()), (Some("[KRA]"), Some("Fusibles +3 côté nord")));
        let apart = parse_form(&Form { tier: Some(1), ..form("Entrepôt", Some("Iron Gate"), Some(12)) }).unwrap();
        assert_eq!(apart.district, Some(districts::Input { name: "Iron Gate".to_owned(), tier: Some(1) }));
        let bare = parse_form(&form("Entrepôt", Some("Fall Rock"), Some(12))).unwrap();
        assert_eq!((bare.clan, bare.notes), (None, None));
        // Correction sans district : il reste celui de la fiche.
        assert_eq!(parse_form(&form("Entrepôt", None, Some(12))).unwrap().district, None);
    }

    #[test]
    fn a_target_form_says_what_is_wrong() {
        assert_eq!(
            parse_form(&form("  ", Some("Fall Rock"), Some(12))).unwrap_err(),
            "Donne un nom à la cible (60 caractères au plus)."
        );
        assert!(parse_form(&form(&"x".repeat(61), Some("Fall Rock"), Some(12))).is_err());
        assert!(parse_form(&form("A", Some("  "), Some(12))).unwrap_err().contains("Fall Rock T2"));
        assert_eq!(parse_form(&form("A", Some("Fall Rock"), Some(52))).unwrap_err(), "La colonie va de 1 à 51.");
        assert_eq!(parse_form(&form("A", Some("Fall Rock"), None)).unwrap_err(), "La colonie va de 1 à 51.");
        let tier_alone = Form { tier: Some(2), ..form("A", None, Some(12)) };
        assert_eq!(parse_form(&tier_alone).unwrap_err(), TIER_WITHOUT_DISTRICT);
        let long_notes = Form { notes: &"n".repeat(1001), ..form("A", Some("Fall Rock"), Some(12)) };
        assert_eq!(parse_form(&long_notes).unwrap_err(), "Les notes tiennent en 1000 caractères.");
    }

    #[test]
    fn the_author_or_the_staff_changes_an_open_target_nobody_a_closed_one() {
        assert_eq!(may_edit("u1", "u1", false, false), Ok(()));
        assert_eq!(may_spot(SPOTS_PER_HOUR - 1), Ok(()));
        assert!(may_spot(SPOTS_PER_HOUR).unwrap_err().contains("en une heure"));
        assert_eq!(may_edit("u9", "u1", true, false), Ok(()));
        assert_eq!(may_edit("u9", "u1", false, false).unwrap_err(), NOT_EDITOR);
        assert_eq!(may_edit("u1", "u1", true, true).unwrap_err(), CLOSED);
    }

    #[test]
    fn a_target_belongs_to_the_cycle_of_its_game_server() {
        let at = crate::util::time::utc(2026, 12, 1, 17, 0, 0);
        let eu = Cycle::sample("EU-0 1810", WipeSource::Computed, at, at);
        let us = Cycle::sample("US-0 2020", WipeSource::Computed, at, at);
        assert_eq!(pick_cycle(&[], None).unwrap_err(), NO_CYCLE);
        assert_eq!(pick_cycle(std::slice::from_ref(&eu), None), Ok("c-EU-0 1810".to_owned()));
        let both = [eu, us];
        assert_eq!(
            pick_cycle(&both, None).unwrap_err(),
            "Plusieurs serveurs de jeu sont en cours : précise celui de la cible."
        );
        assert_eq!(pick_cycle(&both, Some("us02020")), Ok("c-US-0 2020".to_owned()));
        assert_eq!(pick_cycle(&both, Some("c-EU-0 1810")), Ok("c-EU-0 1810".to_owned()));
        assert!(pick_cycle(&both, Some("EU-0 9999")).is_err());
    }

    #[test]
    fn the_forum_post_title_shows_the_name_and_the_place_not_the_status() {
        // Discord limite les renommages d'un fil (deux par dix minutes) : le statut reste dans la fiche.
        assert_eq!(thread_title("Entrepôt", "Fall Rock T2 C12", false), "Entrepôt · Fall Rock T2 C12");
        assert_eq!(thread_title("Entrepôt", "D3 C12", true), "🔒 Entrepôt · D3 C12");
        let longest = format!("{} T3 C51", "é".repeat(districts::NAME_MAX));
        assert!(thread_title(&"é".repeat(NAME_MAX), &longest, true).chars().count() <= 100);
        assert_eq!(op_title("Entrepôt"), "Raid · Entrepôt");
        assert_eq!(op_title(&"x".repeat(NAME_MAX)).chars().count(), 60, "titre d'op : 60 caractères");
    }

    fn capture(name: &str, kind: Option<&str>, size: u64) -> Upload {
        Upload { file_name: name.to_owned(), content_type: kind.map(str::to_owned), size }
    }

    #[test]
    fn captures_are_one_to_four_images_of_five_megabytes_at_most() {
        let png = capture("Capture.PNG", None, 1_000_000);
        let jpeg = capture("photo", Some("image/jpeg"), 5 * 1024 * 1024);
        assert_eq!(check_captures(&[png.clone(), jpeg.clone()]), Ok(vec!["image/png", "image/jpeg"]));
        assert_eq!(check_captures(&[]).unwrap_err(), "Ajoute au moins une capture de la cible.");
        assert_eq!(check_captures(&vec![png.clone(); 5]).unwrap_err(), "4 captures au plus par cible.");
        let heavy = capture("big.png", Some("image/png"), 5 * 1024 * 1024 + 1);
        assert_eq!(check_captures(&[heavy]).unwrap_err(), "« big.png » dépasse 5 Mo : réduis-la ou recadre-la.");
        let text = capture("notes.txt", Some("text/plain"), 10);
        assert_eq!(check_captures(&[text]).unwrap_err(), "« notes.txt » n'est pas une image (PNG, JPEG, WebP ou GIF).");
        assert_eq!(capture_name(2, "image/webp"), "capture-2.webp");
    }
}
