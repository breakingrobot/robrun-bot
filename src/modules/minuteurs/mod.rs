//! Minuteurs de production : culture, labo, congélateur, ouverture de cargo
//! ou de coffre, blanchiment. Chacun lance autant de minuteurs nommés qu'il
//! veut (dans une limite), ses améliorations sont mémorisées, un message privé
//! avec « Relancer » tombe à l'échéance, et le clan voit le tableau de tous les
//! minuteurs en cours. Les durées de référence sont des réglages du serveur,
//! modifiables par le staff sans redéploiement.
//!
//! Ce fichier tient les règles pures (durées, améliorations, noms) ; la base,
//! Discord et le site sont dans les sous-modules.

pub mod actions;
pub mod commands;
pub mod config;
pub mod cron;
pub mod interactions;
pub mod publish;
pub mod service;
pub mod views;

/// Seul envoi de message privé du module (les notifications personnelles s'y brancheront).
pub use publish::notify_due;

use crate::util::time::DbTime;
use jiff::SignedDuration;
use std::collections::HashMap;

/// Nom d'un minuteur, court.
pub const NAME_MAX: usize = 40;
/// Minuteurs en cours par personne et par serveur.
pub const MAX_ACTIVE: usize = 10;
/// Durée saisie à la main : de 1 minute à 24 heures.
pub const CUSTOM_MINUTES_MAX: i64 = 1440;
/// Réacteurs du labo (I à III) et outils d'ouverture de cargo.
pub const REACTOR_MAX: i64 = 3;
pub const TOOLS_MAX: i64 = 3;
/// Gain des outils plafonné : une ouverture dure au moins 10 % du temps nu.
const TOOLS_GAIN_MAX: i64 = 90;
/// Un minuteur terminé reste ce délai après son message privé (pour « Relancer »).
pub const KEEP_HOURS: i64 = 48;

/// Ce qu'on minute.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Culture,
    Labo,
    Congelateur,
    Cargo,
    Coffre,
    Blanchiment,
}

impl Kind {
    pub const ALL: [Self; 6] =
        [Self::Culture, Self::Labo, Self::Congelateur, Self::Cargo, Self::Coffre, Self::Blanchiment];

    pub fn code(self) -> &'static str {
        match self {
            Self::Culture => "CULTURE",
            Self::Labo => "LABO",
            Self::Congelateur => "CONGELATEUR",
            Self::Cargo => "CARGO",
            Self::Coffre => "COFFRE",
            Self::Blanchiment => "BLANCHIMENT",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.code().eq_ignore_ascii_case(code.trim()))
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Culture => "Culture",
            Self::Labo => "Labo",
            Self::Congelateur => "Congélateur",
            Self::Cargo => "Ouverture de cargo",
            Self::Coffre => "Ouverture de coffre",
            Self::Blanchiment => "Blanchiment",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Self::Culture => "🌿",
            Self::Labo => "⚗️",
            Self::Congelateur => "🧊",
            Self::Cargo => "📦",
            Self::Coffre => "🗄️",
            Self::Blanchiment => "💸",
        }
    }
}

/// Unité d'un réglage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Minutes,
    Percent,
}

/// Réglage du serveur : durée de référence ou gain d'une amélioration.
/// Valeurs par défaut tirées de `docs/recherche-rob-run.md`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Setting {
    Culture,
    Ventilateur,
    Pompe,
    LampeUv,
    Reacteur1,
    Reacteur2,
    Reacteur3,
    Congelateur,
    Cargo,
    Coffre,
    Outil,
    Blanchiment,
}

impl Setting {
    pub const ALL: [Self; 12] = [
        Self::Culture,
        Self::Ventilateur,
        Self::Pompe,
        Self::LampeUv,
        Self::Reacteur1,
        Self::Reacteur2,
        Self::Reacteur3,
        Self::Congelateur,
        Self::Cargo,
        Self::Coffre,
        Self::Outil,
        Self::Blanchiment,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Culture => "culture",
            Self::Ventilateur => "culture.ventilateur",
            Self::Pompe => "culture.pompe",
            Self::LampeUv => "culture.lampe_uv",
            Self::Reacteur1 => "labo.reacteur1",
            Self::Reacteur2 => "labo.reacteur2",
            Self::Reacteur3 => "labo.reacteur3",
            Self::Congelateur => "congelateur",
            Self::Cargo => "cargo",
            Self::Coffre => "coffre",
            Self::Outil => "cargo.outil",
            Self::Blanchiment => "blanchiment",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|setting| setting.key() == key.trim())
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Culture => "Culture, sans amélioration",
            Self::Ventilateur => "Culture : gain de vitesse du ventilateur",
            Self::Pompe => "Culture : gain de vitesse de la pompe à eau",
            Self::LampeUv => "Culture : gain de vitesse de la lampe UV",
            Self::Reacteur1 => "Labo, réacteur I (cycles cumulés)",
            Self::Reacteur2 => "Labo, réacteur II (cycles cumulés)",
            Self::Reacteur3 => "Labo, réacteur III (cycles cumulés)",
            Self::Congelateur => "Congélateur",
            Self::Cargo => "Ouverture de cargo, sans outil",
            Self::Coffre => "Ouverture de coffre, sans outil",
            Self::Outil => "Ouverture : temps gagné par outil",
            Self::Blanchiment => "Blanchiment d'un lot",
        }
    }

    pub fn unit(self) -> Unit {
        match self {
            Self::Ventilateur | Self::Pompe | Self::LampeUv | Self::Outil => Unit::Percent,
            _ => Unit::Minutes,
        }
    }

    pub fn default_value(self) -> i64 {
        match self {
            Self::Culture | Self::Reacteur1 | Self::Coffre | Self::Blanchiment => 60,
            Self::Ventilateur => 12,
            Self::Pompe => 14,
            Self::LampeUv => 24,
            Self::Reacteur2 => 54,
            Self::Reacteur3 => 48,
            Self::Congelateur => 6,
            Self::Cargo => 30,
            Self::Outil => 20,
        }
    }

    /// Bornes de la valeur.
    pub fn bounds(self) -> (i64, i64) {
        match self {
            Self::Outil => (0, TOOLS_GAIN_MAX / TOOLS_MAX),
            _ if self.unit() == Unit::Percent => (0, 200),
            _ => (1, CUSTOM_MINUTES_MAX),
        }
    }

    pub fn check(self, value: i64) -> Result<(), String> {
        let (min, max) = self.bounds();
        if (min..=max).contains(&value) {
            return Ok(());
        }
        let unit = match self.unit() {
            Unit::Minutes => "minutes",
            Unit::Percent => "%",
        };
        Err(format!("« {} » va de {min} à {max} {unit}.", self.label()))
    }
}

/// Réglages d'un serveur ; ce qui n'est pas réglé vaut la valeur par défaut.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Durations(HashMap<Setting, i64>);

impl Durations {
    /// Lignes lues en base ; une clé inconnue ou une valeur hors bornes est ignorée.
    pub fn from_rows(rows: impl IntoIterator<Item = (String, i64)>) -> Self {
        Self(
            rows.into_iter()
                .filter_map(|(key, value)| Setting::from_key(&key).map(|setting| (setting, value)))
                .filter(|(setting, value)| setting.check(*value).is_ok())
                .collect(),
        )
    }

    pub fn get(&self, setting: Setting) -> i64 {
        self.0.get(&setting).copied().unwrap_or(setting.default_value())
    }

    /// Le réglage diffère de la valeur par défaut.
    pub fn is_custom(&self, setting: Setting) -> bool {
        self.get(setting) != setting.default_value()
    }
}

/// Améliorations mémorisées d'une personne.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Upgrades {
    pub fan: bool,
    pub pump: bool,
    pub uv_lamp: bool,
    /// Réacteur du labo, 1 à 3.
    pub reactor: i64,
    /// Outils d'ouverture de cargo, 0 à 3.
    pub tools: i64,
}

impl Default for Upgrades {
    fn default() -> Self {
        Self { fan: false, pump: false, uv_lamp: false, reactor: 1, tools: 0 }
    }
}

impl Upgrades {
    pub fn check(&self) -> Result<(), String> {
        if !(1..=REACTOR_MAX).contains(&self.reactor) {
            return Err(format!("Le réacteur du labo va de 1 à {REACTOR_MAX}."));
        }
        if !(0..=TOOLS_MAX).contains(&self.tools) {
            return Err(format!("Les outils d'ouverture vont de 0 à {TOOLS_MAX}."));
        }
        Ok(())
    }

    /// « Ventilateur, lampe UV · réacteur II · 2 outils ».
    pub fn label(&self) -> String {
        let culture: Vec<&str> = [(self.fan, "ventilateur"), (self.pump, "pompe à eau"), (self.uv_lamp, "lampe UV")]
            .into_iter()
            .filter_map(|(on, name)| on.then_some(name))
            .collect();
        let culture = if culture.is_empty() { "culture nue".to_owned() } else { culture.join(", ") };
        let reactor = ["I", "II", "III"].get(usize::try_from(self.reactor - 1).unwrap_or(0)).copied().unwrap_or("I");
        let tools = match self.tools {
            0 => "aucun outil".to_owned(),
            1 => "1 outil".to_owned(),
            n => format!("{n} outils"),
        };
        format!("{} · réacteur {reactor} · {tools}", capitalize(&culture))
    }
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// Durée d'un minuteur selon les améliorations de la personne et les réglages
/// du serveur. Les gains de la culture s'ajoutent en vitesse (60 min / 1,50 =
/// 40 min avec les trois) ; chaque outil retire une part du temps nu.
pub fn duration(kind: Kind, upgrades: &Upgrades, durations: &Durations) -> SignedDuration {
    let minutes = |setting| durations.get(setting) * 60;
    let seconds = match kind {
        Kind::Culture => {
            let gain: i64 = [
                (upgrades.fan, Setting::Ventilateur),
                (upgrades.pump, Setting::Pompe),
                (upgrades.uv_lamp, Setting::LampeUv),
            ]
            .into_iter()
            .filter(|(on, _)| *on)
            .map(|(_, setting)| durations.get(setting))
            .sum();
            (minutes(Setting::Culture) * 100 + (100 + gain) / 2) / (100 + gain)
        }
        Kind::Labo => minutes(match upgrades.reactor {
            3 => Setting::Reacteur3,
            2 => Setting::Reacteur2,
            _ => Setting::Reacteur1,
        }),
        Kind::Congelateur => minutes(Setting::Congelateur),
        Kind::Blanchiment => minutes(Setting::Blanchiment),
        Kind::Cargo | Kind::Coffre => {
            let base = minutes(if kind == Kind::Cargo { Setting::Cargo } else { Setting::Coffre });
            let gain = (upgrades.tools.clamp(0, TOOLS_MAX) * durations.get(Setting::Outil)).min(TOOLS_GAIN_MAX);
            base * (100 - gain) / 100
        }
    };
    SignedDuration::from_secs(seconds.max(60))
}

/// Durée saisie à la main, en minutes.
pub fn custom_duration(minutes: i64) -> Result<SignedDuration, String> {
    if !(1..=CUSTOM_MINUTES_MAX).contains(&minutes) {
        return Err(format!("La durée va de 1 à {CUSTOM_MINUTES_MAX} minutes (24 h)."));
    }
    Ok(SignedDuration::from_mins(minutes))
}

/// Nom saisi, ou le type du minuteur par défaut.
pub fn parse_name(input: Option<&str>, kind: Kind) -> Result<String, String> {
    let name = input.map(str::trim).unwrap_or_default();
    if name.is_empty() {
        return Ok(kind.label().to_owned());
    }
    if name.chars().count() > NAME_MAX {
        return Err(format!("Le nom tient en {NAME_MAX} caractères."));
    }
    Ok(name.to_owned())
}

/// Nom libre parmi les minuteurs en cours de la personne : « Culture »,
/// puis « Culture 2 », « Culture 3 »…
pub fn unique_name(wanted: &str, taken: &[String]) -> String {
    let free = |name: &str| !taken.iter().any(|t| t.to_lowercase() == name.to_lowercase());
    if free(wanted) {
        return wanted.to_owned();
    }
    (2..)
        .map(|n| {
            let suffix = format!(" {n}");
            let room = NAME_MAX.saturating_sub(suffix.chars().count());
            format!("{}{suffix}", wanted.chars().take(room).collect::<String>().trim_end())
        })
        .find(|name| free(name))
        .expect("une infinité de suffixes pour un nombre fini de noms pris")
}

/// Refus quand la personne a déjà `MAX_ACTIVE` minuteurs en cours.
pub fn too_many() -> String {
    format!(
        "Tu as déjà {MAX_ACTIVE} minuteurs en cours : arrête-en un avec `/minuteur arreter` avant d'en lancer un autre."
    )
}

/// Limite de minuteurs en cours.
pub fn may_start(running: usize) -> Result<(), String> {
    if running >= MAX_ACTIVE {
        return Err(too_many());
    }
    Ok(())
}

/// Les minuteurs terminés avant cet instant sont oubliés.
pub fn forget_before(now: DbTime) -> DbTime {
    DbTime(now.0 - SignedDuration::from_hours(KEEP_HOURS))
}

/// « 1 h 05 », « 40 min », « 45 s ».
pub fn duration_label(span: SignedDuration) -> String {
    let seconds = span.as_secs().max(0);
    let (hours, minutes) = (seconds / 3600, (seconds % 3600) / 60);
    match (hours, minutes) {
        (0, 0) => format!("{seconds} s"),
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m:02}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mins(kind: Kind, upgrades: &Upgrades, durations: &Durations) -> i64 {
        duration(kind, upgrades, durations).as_mins()
    }

    #[test]
    fn a_culture_takes_an_hour_and_forty_minutes_with_the_three_upgrades() {
        let durations = Durations::default();
        let bare = Upgrades::default();
        assert_eq!(mins(Kind::Culture, &bare, &durations), 60);
        let full = Upgrades { fan: true, pump: true, uv_lamp: true, ..Upgrades::default() };
        assert_eq!(mins(Kind::Culture, &full, &durations), 40);
        // Lampe seule : 60 / 1,24 = 48 min 23 s.
        let lamp = Upgrades { uv_lamp: true, ..Upgrades::default() };
        assert_eq!(duration(Kind::Culture, &lamp, &durations).as_secs(), 2903);
    }

    #[test]
    fn the_lab_follows_the_reactor_and_tools_shorten_openings() {
        let durations = Durations::default();
        let reactor = |reactor| Upgrades { reactor, ..Upgrades::default() };
        assert_eq!([1, 2, 3].map(|r| mins(Kind::Labo, &reactor(r), &durations)), [60, 54, 48]);
        let tools = |tools| Upgrades { tools, ..Upgrades::default() };
        assert_eq!([0, 1, 2, 3].map(|t| mins(Kind::Cargo, &tools(t), &durations)), [30, 24, 18, 12]);
        assert_eq!(mins(Kind::Coffre, &tools(1), &durations), 48);
        assert_eq!(mins(Kind::Congelateur, &tools(3), &durations), 6);
        assert_eq!(mins(Kind::Blanchiment, &Upgrades::default(), &durations), 60);
    }

    #[test]
    fn server_settings_replace_the_reference_durations() {
        let durations = Durations::from_rows([
            ("culture".to_owned(), 90),
            ("cargo.outil".to_owned(), 30),
            // Clé inconnue ou valeur hors bornes : ignorées, la valeur par défaut reste.
            ("inconnu".to_owned(), 5),
            ("congelateur".to_owned(), 0),
        ]);
        assert_eq!(mins(Kind::Culture, &Upgrades::default(), &durations), 90);
        assert_eq!(mins(Kind::Cargo, &Upgrades { tools: 3, ..Upgrades::default() }, &durations), 3);
        assert_eq!(durations.get(Setting::Congelateur), 6);
        assert!(durations.is_custom(Setting::Culture) && !durations.is_custom(Setting::Congelateur));
    }

    #[test]
    fn settings_stay_within_their_bounds() {
        assert_eq!(Setting::Culture.check(1), Ok(()));
        assert_eq!(Setting::Culture.check(0).unwrap_err(), "« Culture, sans amélioration » va de 1 à 1440 minutes.");
        assert!(Setting::Outil.check(31).is_err(), "trois outils ne retirent jamais plus de 90 %");
        assert_eq!(Setting::Ventilateur.check(0), Ok(()));
        // Toutes les clés tiennent dans un menu Discord et se relisent.
        assert!(Setting::ALL.len() <= 25);
        for setting in Setting::ALL {
            assert_eq!(Setting::from_key(setting.key()), Some(setting));
            assert!(setting.label().chars().count() <= 100);
            assert_eq!(setting.check(setting.default_value()), Ok(()));
        }
    }

    #[test]
    fn kinds_round_trip_through_their_code() {
        for kind in Kind::ALL {
            assert_eq!(Kind::from_code(kind.code()), Some(kind));
        }
        assert_eq!(Kind::from_code(" coffre "), Some(Kind::Coffre));
        assert_eq!(Kind::from_code("four"), None);
    }

    #[test]
    fn upgrades_stay_within_bounds_and_read_well() {
        assert_eq!(Upgrades::default().check(), Ok(()));
        assert!(Upgrades { reactor: 4, ..Upgrades::default() }.check().is_err());
        assert!(Upgrades { tools: -1, ..Upgrades::default() }.check().is_err());
        assert_eq!(Upgrades::default().label(), "Culture nue · réacteur I · aucun outil");
        let some = Upgrades { fan: true, uv_lamp: true, reactor: 2, tools: 2, ..Upgrades::default() };
        assert_eq!(some.label(), "Ventilateur, lampe UV · réacteur II · 2 outils");
    }

    #[test]
    fn a_typed_duration_goes_from_a_minute_to_a_day() {
        assert_eq!(custom_duration(1).unwrap().as_mins(), 1);
        assert_eq!(custom_duration(1440).unwrap().as_hours(), 24);
        assert!(custom_duration(0).is_err());
        assert!(custom_duration(1441).is_err());
    }

    #[test]
    fn names_default_to_the_kind_and_never_repeat() {
        assert_eq!(parse_name(None, Kind::Labo).unwrap(), "Labo");
        assert_eq!(parse_name(Some("  "), Kind::Cargo).unwrap(), "Ouverture de cargo");
        assert_eq!(parse_name(Some(" Plants du nord "), Kind::Culture).unwrap(), "Plants du nord");
        assert!(parse_name(Some(&"x".repeat(41)), Kind::Culture).is_err());
        let taken = ["Culture".to_owned(), "culture 2".to_owned()];
        assert_eq!(unique_name("Labo", &taken), "Labo");
        assert_eq!(unique_name("CULTURE", &taken), "CULTURE 3");
        let long = "y".repeat(40);
        let renamed = unique_name(&long, std::slice::from_ref(&long));
        assert_eq!((renamed.chars().count(), renamed.ends_with(" 2")), (40, true));
    }

    #[test]
    fn a_player_runs_ten_timers_at_most() {
        assert_eq!(may_start(9), Ok(()));
        assert!(may_start(10).unwrap_err().contains("/minuteur arreter"));
    }

    #[test]
    fn finished_timers_are_kept_two_days_and_durations_read_well() {
        let now = crate::util::time::utc(2026, 12, 5, 20, 0, 0);
        assert_eq!(forget_before(now), crate::util::time::utc(2026, 12, 3, 20, 0, 0));
        assert_eq!(duration_label(SignedDuration::from_secs(45)), "45 s");
        assert_eq!(duration_label(SignedDuration::from_mins(40)), "40 min");
        assert_eq!(duration_label(SignedDuration::from_mins(120)), "2 h");
        assert_eq!(duration_label(SignedDuration::from_secs(3900)), "1 h 05");
    }
}
