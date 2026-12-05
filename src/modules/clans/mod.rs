//! Clans adverses : fiche par clan (nom, tag, statut allié, trêve, neutre ou
//! hostile), notes du staff et historique des affrontements.
//!
//! L'historique réunit les affrontements saisis par le staff et ceux que le bot
//! retrouve seul : alertes raid closes dont le clan attaquant nomme le clan, ops
//! closes dont le titre ou le résultat le nomment. Ce fichier tient les règles
//! pures (saisies, reconnaissance d'un clan dans un texte) ; la base, Discord et
//! le site sont dans les sous-modules.

pub mod actions;
pub mod commands;
pub mod service;
pub mod views;

use crate::util::time::DbTime;

/// Bornes des saisies.
pub const NAME_MAX: usize = 40;
pub const TAG_MIN: usize = 2;
pub const TAG_MAX: usize = 8;
pub const NOTE_MAX: usize = 1000;
pub const CLASH_NOTE_MAX: usize = 200;

/// Statut diplomatique d'un clan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    Allie,
    Treve,
    Neutre,
    Hostile,
}

impl Status {
    pub const ALL: [Self; 4] = [Self::Allie, Self::Treve, Self::Neutre, Self::Hostile];

    pub fn code(self) -> &'static str {
        match self {
            Self::Allie => "ALLIE",
            Self::Treve => "TREVE",
            Self::Neutre => "NEUTRE",
            Self::Hostile => "HOSTILE",
        }
    }

    /// Code inconnu en base : neutre.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.code().eq_ignore_ascii_case(code.trim()))
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Allie => "Allié",
            Self::Treve => "Trêve",
            Self::Neutre => "Neutre",
            Self::Hostile => "Hostile",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Self::Allie => "🤝",
            Self::Treve => "🕊️",
            Self::Neutre => "⚪",
            Self::Hostile => "⚔️",
        }
    }
}

/// Issue d'un affrontement, vue du clan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Outcome {
    Victoire,
    Defaite,
    Nul,
}

impl Outcome {
    pub const ALL: [Self; 3] = [Self::Victoire, Self::Defaite, Self::Nul];

    pub fn code(self) -> &'static str {
        match self {
            Self::Victoire => "VICTOIRE",
            Self::Defaite => "DEFAITE",
            Self::Nul => "NUL",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|outcome| outcome.code().eq_ignore_ascii_case(code.trim()))
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Victoire => "Victoire",
            Self::Defaite => "Défaite",
            Self::Nul => "Match nul",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Self::Victoire => "🏆",
            Self::Defaite => "💀",
            Self::Nul => "🤷",
        }
    }
}

/// Nom d'un clan : 1 à 40 caractères, espaces superflus retirés.
pub fn parse_name(raw: &str) -> Result<String, String> {
    let name = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name.chars().count() > NAME_MAX {
        return Err(format!("Le nom du clan tient en 1 à {NAME_MAX} caractères."));
    }
    Ok(name)
}

/// Tag d'un clan : lettres et chiffres, 2 à 8, crochets facultatifs à la saisie.
/// Vide : pas de tag.
pub fn parse_tag(raw: &str) -> Result<Option<String>, String> {
    let trimmed = raw.trim();
    let tag = trimmed.strip_prefix('[').and_then(|t| t.strip_suffix(']')).unwrap_or(trimmed).trim();
    if tag.is_empty() {
        return Ok(None);
    }
    let count = tag.chars().count();
    if !(TAG_MIN..=TAG_MAX).contains(&count) || !tag.chars().all(char::is_alphanumeric) {
        return Err(format!("Le tag tient en {TAG_MIN} à {TAG_MAX} lettres ou chiffres, sans espace (ex. KRA)."));
    }
    Ok(Some(tag.to_owned()))
}

/// Note du staff : 1 à 1000 caractères.
pub fn parse_note(raw: &str) -> Result<String, String> {
    let note = raw.trim();
    if note.is_empty() || note.chars().count() > NOTE_MAX {
        return Err(format!("La note tient en 1 à {NOTE_MAX} caractères."));
    }
    Ok(note.to_owned())
}

/// Précision d'un affrontement saisi : facultative, 200 caractères au plus.
pub fn parse_clash_note(raw: Option<&str>) -> Result<Option<String>, String> {
    let note = raw.map(str::trim).filter(|n| !n.is_empty());
    match note {
        Some(note) if note.chars().count() > CLASH_NOTE_MAX => {
            Err(format!("La précision tient en {CLASH_NOTE_MAX} caractères."))
        }
        note => Ok(note.map(str::to_owned)),
    }
}

/// Libellé d'un clan : « [KRA] Les Krakens » ou le nom seul.
pub fn display_name(name: &str, tag: Option<&str>) -> String {
    match tag {
        Some(tag) => format!("[{tag}] {name}"),
        None => name.to_owned(),
    }
}

/// Mots d'un texte, en minuscules (crochets, ponctuation et espaces séparent).
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

/// Un tag de 3 caractères au plus (« DU », « D3 ») ne se reconnaît qu'entre crochets :
/// seul, c'est trop souvent un mot ordinaire.
pub const SHORT_TAG: usize = 3;

/// Contenus entre crochets d'un texte, espaces retirés (« [ KRA ] » → « KRA »).
fn bracketed(text: &str) -> Vec<&str> {
    text.split('[').skip(1).filter_map(|part| part.split_once(']').map(|(inside, _)| inside.trim())).collect()
}

/// Le texte nomme-t-il le clan ? Par son tag, mot entier (« [KRA] », « kra » ;
/// entre crochets seulement pour un tag court),
/// ou par son nom complet, mots entiers et dans l'ordre. Prudent : un mot du
/// nom seul ne suffit pas (« Les » dans « Les Krakens »).
pub fn mentions(text: &str, name: &str, tag: Option<&str>) -> bool {
    let raw = text;
    let text = words(text);
    if text.is_empty() {
        return false;
    }
    if let Some(tag) = tag {
        let found = if tag.chars().count() <= SHORT_TAG {
            bracketed(raw).iter().any(|inside| inside.to_lowercase() == tag.to_lowercase())
        } else {
            text.contains(&tag.to_lowercase())
        };
        if found {
            return true;
        }
    }
    let name = words(name);
    !name.is_empty() && text.windows(name.len()).any(|window| window == name.as_slice())
}

/// D'où vient un affrontement de l'historique.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// Saisi par le staff (identifiant de la saisie).
    Manuel(String),
    /// Alerte raid close dont le clan attaquant nomme le clan.
    Alerte(String),
    /// Op close dont le titre ou le résultat nomme le clan.
    Op(String),
}

/// Affrontement candidat, avant de savoir quel clan il concerne : le texte
/// où chercher le clan, et ce qu'on montre.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sighting {
    pub source: Source,
    /// Clan d'une saisie du staff ; `None` : le clan est cherché dans `text`.
    pub clan_id: Option<String>,
    pub at: DbTime,
    pub result: Option<Outcome>,
    /// Texte où le clan est cherché (clan attaquant, titre et résultat d'op).
    pub text: String,
    pub title: String,
    pub detail: Option<String>,
}

/// Affrontement retenu pour un clan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    pub source: Source,
    pub at: DbTime,
    pub result: Option<Outcome>,
    pub title: String,
    pub detail: Option<String>,
}

impl From<&Sighting> for Clash {
    fn from(sighting: &Sighting) -> Self {
        Self {
            source: sighting.source.clone(),
            at: sighting.at,
            result: sighting.result,
            title: sighting.title.clone(),
            detail: sighting.detail.clone(),
        }
    }
}

/// Historique d'un clan : ses saisies du staff et les affrontements qui le
/// nomment, le plus récent d'abord.
pub fn history(clan_id: &str, name: &str, tag: Option<&str>, sightings: &[Sighting]) -> Vec<Clash> {
    let mut clashes: Vec<Clash> = sightings
        .iter()
        .filter(|s| match &s.clan_id {
            Some(owner) => owner == clan_id,
            None => mentions(&s.text, name, tag),
        })
        .map(Clash::from)
        .collect();
    clashes.sort_by_key(|clash| std::cmp::Reverse(clash.at));
    clashes
}

/// Bilan d'un clan : victoires, défaites, nuls (issues inconnues non comptées).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub victories: u32,
    pub defeats: u32,
    pub draws: u32,
}

impl Tally {
    pub fn of(clashes: &[Clash]) -> Self {
        let mut tally = Self::default();
        for clash in clashes {
            match clash.result {
                Some(Outcome::Victoire) => tally.victories += 1,
                Some(Outcome::Defaite) => tally.defeats += 1,
                Some(Outcome::Nul) => tally.draws += 1,
                None => {}
            }
        }
        tally
    }

    pub fn total(self) -> u32 {
        self.victories + self.defeats + self.draws
    }
}

/// Heure par défaut d'un affrontement daté sans heure.
pub const CLASH_DEFAULT_TIME: &str = "12:00";

/// Moment d'un affrontement saisi (JJ/MM/AAAA, HH:MM, heure de Paris). Sans
/// date : maintenant ; date sans heure : midi (maintenant, le jour même avant midi).
/// Jamais dans le futur.
pub fn clash_time(date: Option<&str>, time: Option<&str>, now: DbTime) -> Result<DbTime, String> {
    let date = date.map(str::trim).filter(|d| !d.is_empty());
    let time = time.map(str::trim).filter(|t| !t.is_empty());
    if date.is_none() && time.is_none() {
        return Ok(now);
    }
    let today = now.paris().strftime("%d/%m/%Y").to_string();
    let at = crate::util::time::parse_event_date(date.unwrap_or(&today), time.unwrap_or(CLASH_DEFAULT_TIME))
        .ok_or("Date ou heure invalide : la date s'écrit JJ/MM/AAAA, l'heure HH:MM.")?;
    if at <= now {
        return Ok(at);
    }
    match (date, time) {
        // Le jour même sans heure, avant midi : un combat du matin, daté de maintenant.
        (Some(_), None) if at.paris().date() == now.paris().date() => Ok(now),
        (None, Some(_)) => {
            Err("Cette heure n'est pas encore passée aujourd'hui : précise la date (JJ/MM/AAAA).".to_owned())
        }
        _ => Err("Un affrontement se note une fois passé : la date est dans le futur.".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(day: i8, hour: i8) -> DbTime {
        crate::util::time::utc(2026, 12, day, hour, 0, 0)
    }

    #[test]
    fn statuses_and_results_round_trip_through_their_code() {
        for status in Status::ALL {
            assert_eq!(Status::from_code(status.code()), Some(status));
        }
        assert_eq!(Status::from_code(" treve "), Some(Status::Treve));
        assert_eq!(Status::from_code("ennemi"), None);
        for outcome in Outcome::ALL {
            assert_eq!(Outcome::from_code(outcome.code()), Some(outcome));
        }
        assert_eq!(Outcome::from_code("perdu"), None);
    }

    #[test]
    fn a_name_is_trimmed_and_bounded() {
        assert_eq!(parse_name("  Les   Krakens ").unwrap(), "Les Krakens");
        assert!(parse_name("   ").is_err());
        assert!(parse_name(&"x".repeat(41)).is_err());
        assert_eq!(parse_name(&"é".repeat(40)).unwrap().chars().count(), 40);
    }

    #[test]
    fn a_tag_is_short_alphanumeric_with_optional_brackets() {
        assert_eq!(parse_tag(" [KRA] ").unwrap(), Some("KRA".to_owned()));
        assert_eq!(parse_tag("kra2").unwrap(), Some("kra2".to_owned()));
        assert_eq!(parse_tag("").unwrap(), None);
        assert_eq!(parse_tag("[]").unwrap(), None);
        let refused = parse_tag("K").unwrap_err();
        assert!(refused.contains("2 à 8"), "{refused}");
        assert!(parse_tag("KRAKENS99").is_err());
        assert!(parse_tag("K R").is_err());
        assert!(parse_tag("K.R.A").is_err());
    }

    #[test]
    fn notes_are_bounded_and_clash_details_optional() {
        assert_eq!(parse_note("  Base au D3  ").unwrap(), "Base au D3");
        assert!(parse_note(" ").is_err());
        assert!(parse_note(&"x".repeat(1001)).is_err());
        assert_eq!(parse_clash_note(Some("  ")).unwrap(), None);
        assert_eq!(parse_clash_note(None).unwrap(), None);
        assert_eq!(parse_clash_note(Some(" 3v3 ")).unwrap(), Some("3v3".to_owned()));
        assert!(parse_clash_note(Some(&"x".repeat(201))).is_err());
    }

    #[test]
    fn a_clan_shows_its_tag_before_its_name() {
        assert_eq!(display_name("Les Krakens", Some("KRA")), "[KRA] Les Krakens");
        assert_eq!(display_name("Les Krakens", None), "Les Krakens");
    }

    #[test]
    fn a_text_names_a_clan_by_its_tag_or_its_full_name() {
        let tag = Some("KRA");
        assert!(mentions("[KRA]", "Les Krakens", tag));
        assert!(!mentions("raid de kra sur D3", "Les Krakens", tag), "tag court : crochets exigés");
        assert!(mentions("raid de krak sur D3", "Les Krakens", Some("KRAK")));
        assert!(mentions("Défense contre les krakens !", "Les Krakens", tag));
        assert!(mentions("LES KRAKENS", "Les Krakens", None));
        // Prudent : un tag au milieu d'un mot ou un mot du nom seul ne suffisent pas.
        assert!(!mentions("KRAKEN", "Les Krakens", tag));
        assert!(!mentions("les gens", "Les Krakens", tag));
        assert!(!mentions("Krakens", "Les Krakens", None));
        assert!(!mentions("", "Les Krakens", tag));
        // Un tag court (3 caractères au plus) ne compte qu'entre crochets.
        assert!(!mentions("Raid du soir", "Les Dunes", Some("DU")));
        assert!(mentions("Repoussés par [DU]", "Les Dunes", Some("DU")));
        assert!(mentions("Repoussés par [du ]", "Les Dunes", Some("DU")));
    }

    #[test]
    fn a_clash_is_dated_now_by_default_and_never_in_the_future() {
        let now = crate::util::time::paris(2026, 12, 5, 21, 30, 0);
        assert_eq!(clash_time(None, Some(" "), now), Ok(now));
        assert_eq!(clash_time(Some("04/12/2026"), None, now), Ok(crate::util::time::paris(2026, 12, 4, 12, 0, 0)));
        assert_eq!(clash_time(None, Some("20:15"), now), Ok(crate::util::time::paris(2026, 12, 5, 20, 15, 0)));
        assert!(clash_time(Some("31/02/2026"), None, now).unwrap_err().contains("JJ/MM/AAAA"));
        assert!(clash_time(None, Some("22:00"), now).unwrap_err().contains("précise la date"));
        // Le jour même, sans heure, avant midi : maintenant (un combat du matin).
        let morning = crate::util::time::paris(2026, 12, 5, 9, 30, 0);
        assert_eq!(clash_time(Some("05/12/2026"), None, morning), Ok(morning));
        assert!(clash_time(Some("06/12/2026"), None, morning).unwrap_err().contains("futur"));
    }

    fn sighting(source: Source, at: DbTime, text: &str, result: Option<Outcome>) -> Sighting {
        let clan_id = match &source {
            Source::Manuel(_) => Some(if text.is_empty() { "c1" } else { text }.to_owned()),
            _ => None,
        };
        Sighting { source, clan_id, at, result, text: text.to_owned(), title: text.to_owned(), detail: None }
    }

    #[test]
    fn the_history_keeps_manual_entries_and_what_names_the_clan_latest_first() {
        let sightings = vec![
            sighting(Source::Alerte("a1".into()), at(2, 20), "[KRA]", Some(Outcome::Victoire)),
            sighting(Source::Alerte("a2".into()), at(3, 20), "[ZOO]", Some(Outcome::Defaite)),
            sighting(Source::Op("o1".into()), at(4, 20), "Raid sur les Krakens", Some(Outcome::Defaite)),
            sighting(Source::Manuel("m1".into()), at(1, 12), "", Some(Outcome::Nul)),
            // Saisie du staff sur un autre clan.
            sighting(Source::Manuel("m2".into()), at(1, 13), "c2", Some(Outcome::Victoire)),
        ];
        let clashes = history("c1", "Les Krakens", Some("KRA"), &sightings);
        let sources: Vec<_> = clashes.iter().map(|c| c.source.clone()).collect();
        assert_eq!(sources, vec![Source::Op("o1".into()), Source::Alerte("a1".into()), Source::Manuel("m1".into())]);
        let tally = Tally::of(&clashes);
        assert_eq!(tally, Tally { victories: 1, defeats: 1, draws: 1 });
        assert_eq!(tally.total(), 3);
        assert_eq!(Tally::of(&[]), Tally::default());
    }
}
