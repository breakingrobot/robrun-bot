//! ROB RUN Wiki : matériel des braquages (perceuses, mini-perceuses, cartes,
//! clés, clé USB), relu chaque jour sur robrunwiki.com et montré sur Discord
//! avec ses crédits.
//!
//! Le wiki autorise la reprise de ses données, tableaux et textes à condition
//! de citer « ROB RUN Wiki » avec un lien actif vers la page source, la version
//! du jeu, et ce qui a été modifié (ici : traduit et reformaté par le bot). Ses
//! calculateurs, sa carte, ses schémas, sa mise en forme et son code ne sont
//! jamais repris : le bot n'en garde que les faits (`docs/recherche-rob-run.md`).
//!
//! Les données lues sont **globales** (les mêmes pour tous les serveurs) ;
//! seuls les réglages d'affichage (salon du panneau) sont propres à un serveur.
//! Ce fichier tient le modèle et les règles pures (matériel total, noms
//! traduits) ; la lecture des pages, la base, la synchronisation et Discord
//! sont dans les sous-modules.

pub mod commands;
pub mod config;
pub mod homonyms;
pub mod interactions;
pub mod panel;
pub mod parse;
pub mod service;
pub mod sync;
pub mod views;

use serde::{Deserialize, Serialize};

/// Adresse du wiki, version anglaise (noms d'objets tels qu'en jeu).
pub const BASE_URL: &str = "https://robrunwiki.com";

/// Sorte de page lue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Braquage ou événement de la ville (`/en/robberies/…`).
    Heist,
    /// Bâtiment avec des portes verrouillées (`/en/buildings/…`).
    Building,
}

impl Kind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Heist => "heist",
            Self::Building => "building",
        }
    }

    /// Dossier de la page sur le wiki.
    pub fn folder(self) -> &'static str {
        match self {
            Self::Heist => "robberies",
            Self::Building => "buildings",
        }
    }
}

/// Statut d'un braquage selon le wiki.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Availability {
    Available,
    Limited,
    Unavailable,
}

impl Availability {
    /// D'après la classe CSS du wiki (`available`, `limited`, `unavailable`).
    pub fn from_class(class: &str) -> Option<Self> {
        match class.trim() {
            "available" => Some(Self::Available),
            "limited" => Some(Self::Limited),
            "unavailable" => Some(Self::Unavailable),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Available => "Disponible",
            Self::Limited => "Données incomplètes",
            Self::Unavailable => "Indisponible",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Self::Available => "🟢",
            Self::Limited => "🟡",
            Self::Unavailable => "🔴",
        }
    }
}

/// Ce qu'il y a derrière une porte : « 3 large safes ».
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Behind {
    pub count: u32,
    pub what: String,
}

/// Objet à apporter pour une porte : « Mini Drill ×3 », « USB Hacking Tool —
/// 2 points per computer ».
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bring {
    pub item: String,
    /// Nombre d'exemplaires (×N).
    pub count: Option<u32>,
    /// Points dépensés par ordinateur (outils cumulatifs comme la clé USB).
    pub points_per: Option<u32>,
}

/// Porte verrouillée : l'outil ou la clé qui l'ouvre, et ce qu'elle cache.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Door {
    /// Outil ou clé, nom anglais du jeu (« Drill », « Room Key Gas Station (left) »).
    pub opener: String,
    /// Ce qu'elle ouvre (« the vault », « a locked room »).
    pub opens: Option<String>,
    pub behind: Vec<Behind>,
    pub bring: Vec<Bring>,
    /// Butin derrière la porte (noms seulement, jamais les prix).
    pub inside: Vec<String>,
}

/// Cible lue sur le wiki : un braquage ou un bâtiment à portes verrouillées.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    /// Chemin sans la langue : `buildings/city_bank`, `robberies/bank-vault`.
    pub slug: String,
    pub kind: Kind,
    pub name: String,
    /// Page source, lien actif des crédits.
    pub url: String,
    /// Rubrique du wiki (« Grand heist », « Large Business »).
    pub category: Option<String>,
    /// Braquage : bâtiment où il a lieu.
    pub location: Option<String>,
    pub district: Option<String>,
    pub status: Option<Availability>,
    /// Braquage : ce qu'il faut pour commencer (colonne « What you need »).
    pub needs: Vec<String>,
    /// Braquage : page du bâtiment (`buildings/city_bank`).
    pub building: Option<String>,
    pub doors: Vec<Door>,
    /// Date de vérification annoncée par la page (`AAAA-MM-JJ`).
    pub checked_on: Option<String>,
    /// Version du jeu des données (« 0.7.0 »).
    pub game_version: Option<String>,
    /// Bâtiment : la version vient des pages des braquages (la sienne n'en donne pas).
    #[serde(default)]
    pub version_from_heists: bool,
    /// Qualificatif d'une cible homonyme (« Est », « Pont ») : calculé à la
    /// lecture de la base sur l'ensemble des cibles, jamais enregistré.
    #[serde(skip)]
    pub qualifier: Option<homonyms::Qualifier>,
}

impl Target {
    /// Nom affiché dans un texte Markdown hors lien, qualifié s'il a des
    /// homonymes : « Convenience Store (Est) », « Shop (n° 1) ». Le nom arrive
    /// neutralisé de la lecture, le qualificatif est échappé ici : chaque
    /// texte l'est une fois.
    pub fn label(&self) -> String {
        match &self.qualifier {
            Some(qualifier) => format!("{} ({})", self.name, qualifier.markdown()),
            None => self.name.clone(),
        }
    }

    /// Libellé de la fiche et de l'encart, hors lien : celui de
    /// [`Self::label`], plus le nom de la page quand seul un numéro distingue
    /// la cible (« Shop (n° 1 · `shop_alpha`) »).
    pub fn full_label(&self) -> String {
        match (&self.qualifier, self.page()) {
            (Some(qualifier), Some(page)) => format!("{} ({} · `{page}`)", self.name, qualifier.markdown()),
            _ => self.label(),
        }
    }

    /// Texte d'un lien masqué vers la page : le libellé du menu, inerte sans
    /// barre oblique ([`parse::link_text`]).
    pub fn link_label(&self) -> String {
        parse::link_text(&self.plain_label())
    }

    /// Nom de la page d'une cible que seul un numéro distingue (dernier
    /// recours des homonymes), à montrer à part : jamais dans un lien.
    pub fn page(&self) -> Option<&str> {
        match &self.qualifier {
            Some(homonyms::Qualifier::Path { path, .. }) => Some(path),
            _ => None,
        }
    }

    /// Nom affiché tel quel (menus, autocomplétion, boutons) : sans
    /// échappement, et jamais le chemin brut.
    pub fn plain_label(&self) -> String {
        match &self.qualifier {
            Some(qualifier) => format!("{} ({})", plain(&self.name), qualifier.plain()),
            None => plain(&self.name),
        }
    }

    /// Matériel total à apporter.
    pub fn kit(&self) -> Kit {
        kit(&self.doors)
    }
}

/// Famille d'objet, pour regrouper et traduire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tool {
    Drill,
    MiniDrill,
    IdCard,
    Keycard,
    RoomKey,
    SafeKey,
    Usb,
    GlassCutter,
    Jammer,
    Other,
}

impl Tool {
    /// D'après le nom anglais du jeu (les clés portent le nom de leur bâtiment).
    pub fn of(name: &str) -> Self {
        let name = name.trim().to_lowercase();
        let starts = |prefix: &str| name.starts_with(prefix);
        if starts("mini drill") {
            Self::MiniDrill
        } else if starts("drill") {
            Self::Drill
        } else if starts("id card") || name.contains("id card") {
            Self::IdCard
        } else if starts("keycard") {
            Self::Keycard
        } else if starts("room key") {
            Self::RoomKey
        } else if starts("safe key") {
            Self::SafeKey
        } else if starts("usb") {
            Self::Usb
        } else if starts("glass cutter") {
            Self::GlassCutter
        } else if starts("jammer") {
            Self::Jammer
        } else {
            Self::Other
        }
    }

    /// Nom français ; `None` : le nom anglais seul.
    pub fn french(self) -> Option<&'static str> {
        Some(match self {
            Self::Drill => "Perceuse",
            Self::MiniDrill => "Mini-perceuse",
            Self::IdCard => "Carte d'identité",
            Self::Keycard => "Carte magnétique",
            Self::RoomKey => "Clé de salle",
            Self::SafeKey => "Clé de coffre",
            Self::Usb => "Clé USB de piratage",
            Self::GlassCutter => "Coupe-verre",
            Self::Jammer => "Brouilleur",
            Self::Other => return None,
        })
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Self::Drill => "🔩",
            Self::MiniDrill => "🪛",
            Self::IdCard | Self::Keycard => "💳",
            Self::RoomKey | Self::SafeKey => "🔑",
            Self::Usb => "💾",
            Self::GlassCutter | Self::Jammer | Self::Other => "🧰",
        }
    }
}

/// Nom affiché : français avec l'original entre parenthèses (« Mini-perceuse
/// (Mini Drill) »), ou l'original seul s'il n'a pas de traduction.
pub fn item_label(name: &str) -> String {
    match Tool::of(name).french() {
        Some(french) => format!("{french} ({name})"),
        None => name.to_owned(),
    }
}

/// Objet du matériel total.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Need {
    pub tool: Tool,
    /// Nom anglais du jeu.
    pub name: String,
    pub count: u32,
}

/// Matériel total d'une cible : un exemplaire par porte de l'outil ou de la
/// clé qui l'ouvre (les clés de même nom s'additionnent), plus ce qu'il faut
/// apporter derrière (mini-perceuses…). La clé USB se compte en points (points
/// par ordinateur × ordinateurs) ; le wiki ne les donne pas toujours.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kit {
    pub needs: Vec<Need>,
    pub usb_points: u32,
    /// Une clé USB est demandée sans nombre de points.
    pub usb_unspecified: bool,
}

impl Kit {
    /// Exemplaires d'une famille d'objets.
    pub fn count(&self, tools: &[Tool]) -> u32 {
        self.needs.iter().filter(|need| tools.contains(&need.tool)).fold(0, |sum, need| sum.saturating_add(need.count))
    }
}

/// Ordinateurs à pirater derrière une porte.
fn computers(door: &Door) -> u32 {
    door.behind
        .iter()
        .filter(|b| b.what.to_lowercase().contains("computer"))
        .fold(0, |sum, b| sum.saturating_add(b.count))
}

/// Matériel total des portes d'une cible, perceuses d'abord.
pub fn kit(doors: &[Door]) -> Kit {
    let mut kit = Kit::default();
    let mut add = |name: &str, count: u32| {
        let tool = Tool::of(name);
        // Perceuses et mini-perceuses s'additionnent par famille, les clés par nom.
        let same = |need: &&mut Need| match tool {
            Tool::Drill | Tool::MiniDrill => need.tool == tool,
            _ => need.name.eq_ignore_ascii_case(name),
        };
        match kit.needs.iter_mut().find(same) {
            Some(need) => need.count = need.count.saturating_add(count),
            None => kit.needs.push(Need { tool, name: name.trim().to_owned(), count }),
        }
    };
    for door in doors {
        add(&door.opener, 1);
        for bring in &door.bring {
            if Tool::of(&bring.item) == Tool::Usb || bring.points_per.is_some() {
                kit.usb_unspecified |= bring.points_per.is_none();
                continue;
            }
            add(&bring.item, bring.count.unwrap_or(1));
        }
    }
    kit.usb_points = doors
        .iter()
        .flat_map(|door| door.bring.iter().map(move |bring| (door, bring)))
        .filter_map(|(door, bring)| bring.points_per.map(|per| per.saturating_mul(computers(door).max(1))))
        .fold(0, u32::saturating_add);
    kit.needs.sort_by(|a, b| a.tool.cmp(&b.tool).then_with(|| a.name.cmp(&b.name)));
    kit
}

/// Traductions des mots du wiki montrés tels quels (pièces, contenants,
/// remarques) ; le reste garde son anglais d'origine.
const PHRASES: &[(&str, &str, &str)] = &[
    // (anglais, français singulier, français pluriel)
    ("large safe", "grand coffre", "grands coffres"),
    ("deposit box", "coffre de dépôt", "coffres de dépôt"),
    ("cabinet", "armoire", "armoires"),
    ("computer to hack", "ordinateur à pirater", "ordinateurs à pirater"),
    ("the vault", "la salle forte", "la salle forte"),
    ("a locked room", "une salle verrouillée", "une salle verrouillée"),
    ("a safe", "un petit coffre", "un petit coffre"),
    ("cannot be obtained", "impossible à obtenir", "impossible à obtenir"),
    ("consumed", "consommé", "consommé"),
    // Rubriques du wiki.
    ("grand heist", "Grand braquage", "Grand braquage"),
    ("city event", "Événement de la ville", "Événement de la ville"),
    ("large business", "Grand commerce", "Grand commerce"),
    ("medium business", "Commerce moyen", "Commerce moyen"),
    ("small business", "Petit commerce", "Petit commerce"),
];

/// Singulier anglais d'un mot du wiki (« large safes » → « large safe »).
fn singular(text: &str) -> String {
    let text = text.trim();
    for (plural, single) in [("boxes", "box"), ("computers to hack", "computer to hack")] {
        if let Some(stem) = text.strip_suffix(plural) {
            return format!("{stem}{single}");
        }
    }
    text.strip_suffix('s').unwrap_or(text).to_owned()
}

/// Traduit un mot du wiki connu, sinon le rend tel quel.
pub fn phrase(text: &str, count: u32) -> String {
    let lower = text.trim().to_lowercase();
    let single = singular(&lower);
    PHRASES.iter().find(|(english, _, _)| *english == lower || *english == single).map_or_else(
        || text.trim().to_owned(),
        |(_, one, many)| if count > 1 { (*many).to_owned() } else { (*one).to_owned() },
    )
}

/// « Drill, bank ID card (cannot be obtained) » : les remarques entre
/// parenthèses traduites, les noms d'objets gardés.
pub fn need_label(need: &str) -> String {
    match need.split_once('(') {
        Some((name, rest)) => {
            let remark = rest.trim_end_matches(')');
            format!("{} ({})", name.trim(), phrase(remark, 1))
        }
        None => need.trim().to_owned(),
    }
}

/// Texte du wiki sans ses échappements Markdown (`\*` → `*`, espace sans
/// chasse retiré) : pour les libellés de menu et d'autocomplétion, que Discord
/// affiche tels quels, et les comparaisons.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().filter(|&c| c != '\u{200B}');
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.extend(chars.next()),
            c => out.push(c),
        }
    }
    out
}

/// Nom comparable entre l'encyclopédie et le wiki : minuscules, sans accents
/// ni ponctuation.
pub fn comparable(name: &str) -> String {
    deunicode::deunicode(name).to_lowercase().chars().filter(char::is_ascii_alphanumeric).collect()
}

/// Cibles du wiki qui correspondent à une fiche de braquage de l'encyclopédie
/// (même nom de bâtiment ou de braquage). Plusieurs bâtiments peuvent porter le
/// même nom (deux pharmacies) : toutes sont rendues.
pub fn matching<'a>(targets: &'a [Target], fiche_name: &str) -> Vec<&'a Target> {
    let wanted = comparable(fiche_name);
    if wanted.is_empty() {
        return Vec::new();
    }
    targets.iter().filter(|target| comparable(&target.name) == wanted).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn door(opener: &str, behind: &[(u32, &str)], bring: &[(&str, Option<u32>, Option<u32>)]) -> Door {
        Door {
            opener: opener.to_owned(),
            opens: None,
            behind: behind.iter().map(|(count, what)| Behind { count: *count, what: (*what).to_owned() }).collect(),
            bring: bring
                .iter()
                .map(|(item, count, points_per)| Bring {
                    item: (*item).to_owned(),
                    count: *count,
                    points_per: *points_per,
                })
                .collect(),
            inside: Vec::new(),
        }
    }

    pub fn target(slug: &str, kind: Kind, name: &str, doors: Vec<Door>) -> Target {
        Target {
            slug: slug.to_owned(),
            kind,
            name: name.to_owned(),
            url: format!("{BASE_URL}/en/{slug}/"),
            category: None,
            location: None,
            district: Some("Downtown".to_owned()),
            status: None,
            needs: Vec::new(),
            building: None,
            doors,
            checked_on: Some("2026-11-13".to_owned()),
            game_version: Some("0.7.0".to_owned()),
            version_from_heists: false,
            qualifier: None,
        }
    }

    #[test]
    fn items_are_grouped_by_family_from_their_game_name() {
        assert_eq!(Tool::of("Drill"), Tool::Drill);
        assert_eq!(Tool::of("Mini Drill"), Tool::MiniDrill);
        assert_eq!(Tool::of("ID Card Looty Bay Bank"), Tool::IdCard);
        assert_eq!(Tool::of("bank ID card"), Tool::IdCard);
        assert_eq!(Tool::of("Keycard Art Gallery"), Tool::Keycard);
        assert_eq!(Tool::of("Room Key Gas Station (left)"), Tool::RoomKey);
        assert_eq!(Tool::of("Safe Key Strip Club"), Tool::SafeKey);
        assert_eq!(Tool::of("USB Hacking Tool"), Tool::Usb);
        assert_eq!(Tool::of("Glass cutter"), Tool::GlassCutter);
        assert_eq!(Tool::of("Banana"), Tool::Other);
        assert_eq!(item_label("Mini Drill"), "Mini-perceuse (Mini Drill)");
        assert_eq!(item_label("Banana"), "Banana", "sans traduction : l'original seul");
    }

    #[test]
    fn the_kit_counts_drills_mini_drills_keys_and_usb_points() {
        let doors = [
            door("Drill", &[(3, "large safes"), (12, "deposit boxes")], &[("Mini Drill", Some(3), None)]),
            door("ID Card Test Bank", &[], &[]),
        ];
        let kit = kit(&doors);
        assert_eq!(kit.count(&[Tool::Drill]), 1);
        assert_eq!(kit.count(&[Tool::MiniDrill]), 3);
        assert_eq!(kit.count(&[Tool::IdCard]), 1);
        assert_eq!(kit.needs[0].tool, Tool::Drill, "perceuses d'abord");
        assert_eq!(kit.usb_points, 0);

        let station = [
            door(
                "Room Key Test Station (left)",
                &[(1, "large safe"), (1, "computer to hack")],
                &[("Mini Drill", Some(1), None), ("USB Hacking Tool", None, Some(1))],
            ),
            door(
                "Room Key Test Station (right)",
                &[(2, "large safes"), (2, "computers to hack")],
                &[("Mini Drill", Some(2), None), ("USB Hacking Tool", None, Some(2))],
            ),
            door("Safe Key Test Station", &[], &[]),
        ];
        let kit = super::kit(&station);
        assert_eq!(kit.count(&[Tool::MiniDrill]), 3, "additionnées sur les portes");
        assert_eq!(kit.count(&[Tool::RoomKey]), 2, "une clé par porte");
        assert_eq!(kit.count(&[Tool::SafeKey]), 1);
        assert_eq!(kit.usb_points, 1 + 2 * 2, "points par ordinateur × ordinateurs");
        assert_eq!(super::kit(&[]), Kit::default());
        assert!(!kit.usb_unspecified);
    }

    #[test]
    fn the_kit_adds_same_name_keys_keeps_usb_without_points_and_never_overflows() {
        let doors =
            [door("Room Key Test", &[], &[]), door("room key test", &[], &[]), door("Room Key Other", &[], &[])];
        let kit = kit(&doors);
        assert_eq!(kit.count(&[Tool::RoomKey]), 3);
        assert_eq!(kit.needs.len(), 2, "une porte = un exemplaire, même nom additionné");

        let usb = kit_of_usb(None);
        assert!(usb.usb_unspecified, "« Bring: USB Hacking Tool » sans points : montré, pas écarté");
        assert_eq!(usb.usb_points, 0);

        let huge = [
            door("Drill", &[(u32::MAX, "computers to hack")], &[("Mini Drill", Some(u32::MAX), None)]),
            door("Drill", &[], &[("Mini Drill", Some(u32::MAX), None), ("USB Hacking Tool", None, Some(u32::MAX))]),
        ];
        let kit = super::kit(&huge);
        assert_eq!(kit.count(&[Tool::MiniDrill]), u32::MAX, "plafonné, pas de débordement");
        assert_eq!(kit.count(&[Tool::Drill, Tool::MiniDrill]), u32::MAX);
        assert_eq!(super::kit(&huge[..1]).usb_points, 0);
        let points = super::kit(&[door("Drill", &[(u32::MAX, "computers")], &[("USB", None, Some(9))])]);
        assert_eq!(points.usb_points, u32::MAX);
    }

    fn kit_of_usb(points: Option<u32>) -> Kit {
        kit(&[door("Drill", &[(2, "computers to hack")], &[("USB Hacking Tool", None, points)])])
    }

    #[test]
    fn plain_undoes_the_markdown_escaping_for_menus() {
        let escaped = crate::modules::wiki::parse::neutralize("**Gold** @here [x](https://a.b) <@&1>");
        assert_eq!(plain(&escaped), "**Gold** @here [x](https://a.b) <@&1>");
        assert_eq!(plain("Bank"), "Bank");
    }

    #[test]
    fn known_wiki_words_are_translated_and_the_rest_kept() {
        assert_eq!(phrase("large safes", 3), "grands coffres");
        assert_eq!(phrase("large safe", 1), "grand coffre");
        assert_eq!(phrase("deposit boxes", 12), "coffres de dépôt");
        assert_eq!(phrase("computer to hack", 1), "ordinateur à pirater");
        assert_eq!(phrase("the vault", 1), "la salle forte");
        assert_eq!(phrase("weapon racks", 2), "weapon racks", "inconnu : gardé en anglais");
        assert_eq!(need_label("Jammer (cannot be obtained)"), "Jammer (impossible à obtenir)");
        assert_eq!(need_label("Drill"), "Drill");
    }

    #[test]
    fn encyclopedia_heists_match_wiki_targets_by_name() {
        let targets = [
            target("buildings/a", Kind::Building, "Looty Bay Bank", Vec::new()),
            target("buildings/b", Kind::Building, "Pharmacy", Vec::new()),
            target("buildings/c", Kind::Building, "Pharmacy", Vec::new()),
            target("robberies/d", Kind::Heist, "Gold Vault Heist", Vec::new()),
        ];
        assert_eq!(matching(&targets, "looty bay  bank")[0].slug, "buildings/a");
        assert_eq!(matching(&targets, "Pharmacy").len(), 2, "homonymes : toutes");
        assert!(matching(&targets, "Cottage No. 3").is_empty());
        assert!(matching(&targets, "  ").is_empty());
    }
}
