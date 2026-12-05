//! Notifications personnelles : chaque type de notification du bot se règle
//! par membre (message privé, mention, rien), avec des heures de silence (heure
//! de Paris) et des défauts fixés par le staff. Les rappels d'op restent
//! imposés à qui vient.
//!
//! API publique unique : [`decide`] (pure) dit comment prévenir une personne ;
//! [`send::deliver`] l'applique à une liste de destinataires. Tout module qui
//! prévient quelqu'un passe par là. Ce fichier tient les règles pures ; la base
//! et Discord sont dans les sous-modules.

pub mod commands;
pub mod send;
pub mod service;

use crate::util::time::DbTime;
use std::collections::HashMap;

/// Type de notification. Un nouveau type : une variante ici, dans `ALL`, et
/// un appel à `send::deliver` dans le module qui prévient.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// Alerte raid : défenseurs en jeu prévenus en premier.
    RaidAlert,
    /// « Préviens-moi quand mon équipe se connecte ».
    TeamOnline,
    /// Rappels 24 h et 1 h avant le wipe.
    CycleReminder,
    /// Rappels d'op à qui a répondu Présent ou Retard : imposés.
    OpReminder,
    /// Minuteur de production arrivé à échéance (module Minuteurs).
    ProductionTimer,
    /// Recherche de mates d'une activité suivie (module Recherche de mates).
    MatesSearch,
}

impl Kind {
    pub const ALL: [Self; 6] = [
        Self::RaidAlert,
        Self::TeamOnline,
        Self::CycleReminder,
        Self::OpReminder,
        Self::ProductionTimer,
        Self::MatesSearch,
    ];

    /// Code stable (base, API, commandes).
    pub fn code(self) -> &'static str {
        match self {
            Self::RaidAlert => "raid",
            Self::TeamOnline => "equipe_en_jeu",
            Self::CycleReminder => "rappel_wipe",
            Self::OpReminder => "rappel_op",
            Self::ProductionTimer => "minuteur",
            Self::MatesSearch => "mates",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.code() == code.trim())
    }

    /// Libellé court (choix des commandes, 100 caractères au plus).
    pub fn label(self) -> &'static str {
        match self {
            Self::RaidAlert => "Alerte raid (défenseurs en jeu)",
            Self::TeamOnline => "Mon équipe se connecte",
            Self::CycleReminder => "Rappels du wipe (24 h et 1 h avant)",
            Self::OpReminder => "Rappels d'op",
            Self::ProductionTimer => "Minuteur de production terminé",
            Self::MatesSearch => "Recherche de mates d'une activité suivie",
        }
    }

    /// Ce que couvre le type, et où tombe la mention. Tournure impersonnelle :
    /// le texte sert sur Discord (tutoiement) comme sur le site (vouvoiement).
    pub fn description(self) -> &'static str {
        match self {
            Self::RaidAlert => {
                "Une base du clan est attaquée pendant une partie, rôle Défense actif. Mention : salon d'alerte."
            }
            Self::TeamOnline => {
                "Un coéquipier lance le jeu (abonnement « mon équipe se connecte »). Mention : fil de l'équipe."
            }
            Self::CycleReminder => {
                "Rappels avant le wipe, en plus de l'annonce du salon. Mention : salon d'annonce du cycle."
            }
            Self::OpReminder => "Rappels d'une op avec la réponse Présent ou Retard : toujours en message privé.",
            Self::ProductionTimer => {
                "Un minuteur de production arrive à échéance. Pas de salon : la mention devient un message privé."
            }
            Self::MatesSearch => "Un groupe se cherche pour une activité suivie. Mention : salon des recherches.",
        }
    }

    /// Imposé : toujours en message privé, sans heures de silence.
    pub fn imposed(self) -> bool {
        self == Self::OpReminder
    }

    /// Défaut d'usine, tant que le staff n'en fixe pas un autre.
    pub fn factory_default(self) -> Delivery {
        match self {
            // Les rappels du wipe sont déjà annoncés dans le salon : rien de plus par défaut.
            Self::CycleReminder => Delivery::Off,
            Self::MatesSearch => Delivery::Mention,
            _ => Delivery::Dm,
        }
    }

    /// Branché : un module envoie déjà ce type. Un type ajouté avant son module
    /// reste à `false` (masqué de `/notifications` et du site) jusqu'au branchement.
    pub fn branched(self) -> bool {
        match self {
            Self::RaidAlert
            | Self::TeamOnline
            | Self::CycleReminder
            | Self::OpReminder
            | Self::ProductionTimer
            | Self::MatesSearch => true,
        }
    }

    /// Types montrés aux membres (Discord, site) : ceux qui sont branchés.
    pub fn shown() -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().filter(|kind| kind.branched())
    }

    /// Types que chacun règle (branchés, et pas imposés).
    pub fn adjustable() -> impl Iterator<Item = Self> {
        Self::shown().filter(|kind| !kind.imposed())
    }
}

/// Façon de prévenir.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Delivery {
    Dm,
    Mention,
    Off,
}

impl Delivery {
    pub const ALL: [Self; 3] = [Self::Dm, Self::Mention, Self::Off];

    pub fn code(self) -> &'static str {
        match self {
            Self::Dm => "dm",
            Self::Mention => "mention",
            Self::Off => "off",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|delivery| delivery.code() == code.trim())
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dm => "Message privé",
            Self::Mention => "Mention",
            Self::Off => "Rien",
        }
    }
}

/// Refus de régler un type imposé.
pub const IMPOSED: &str = "Les rappels d'op sont imposés à qui a répondu Présent ou Retard : ils ne se règlent pas.";
pub const UNKNOWN_KIND: &str = "Type de notification inconnu : choisis-le dans la liste de `/notifications regler`.";

/// Type réglable d'après son code ; l'erreur dit pourquoi.
pub fn adjustable_kind(code: &str) -> Result<Kind, String> {
    match Kind::from_code(code) {
        Some(kind) if kind.imposed() => Err(IMPOSED.to_owned()),
        Some(kind) if kind.branched() => Ok(kind),
        _ => Err(UNKNOWN_KIND.to_owned()),
    }
}

/// D'où vient la façon de prévenir qui s'applique.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Imposed,
    Choice,
    Staff,
    Factory,
}

/// Façon qui s'applique hors heures de silence, et sa source.
pub fn effective(kind: Kind, choice: Option<Delivery>, default: Option<Delivery>) -> (Delivery, Source) {
    match (kind.imposed(), choice, default) {
        (true, _, _) => (Delivery::Dm, Source::Imposed),
        (false, Some(choice), _) => (choice, Source::Choice),
        (false, None, Some(default)) => (default, Source::Staff),
        (false, None, None) => (kind.factory_default(), Source::Factory),
    }
}

/// Minutes dans une journée.
const DAY_MINUTES: u16 = 24 * 60;

/// Heures de silence, heure de Paris : de `start` (compris) à `end` (exclu),
/// en minutes depuis minuit. `start > end` passe minuit (23:00 → 07:00).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuietHours {
    pub start: u16,
    pub end: u16,
}

impl QuietHours {
    /// `None` si une borne sort de la journée ou si les deux sont égales.
    pub fn new(start: u16, end: u16) -> Option<Self> {
        (start < DAY_MINUTES && end < DAY_MINUTES && start != end).then_some(Self { start, end })
    }

    /// Lit deux heures « HH:MM » (ou « 23h00 ») ; l'erreur dit quoi corriger.
    pub fn parse(start: &str, end: &str) -> Result<Self, String> {
        let (Some(from), Some(to)) = (parse_clock(start), parse_clock(end)) else {
            return Err(
                "Donne les heures de silence au format HH:MM (heure de Paris), par exemple 23:00 et 07:30.".to_owned()
            );
        };
        Self::new(from, to).ok_or_else(|| "Le début et la fin des heures de silence doivent différer.".to_owned())
    }

    /// La minute `minute` (depuis minuit) tombe-t-elle dans le silence ?
    pub fn contains(self, minute: u16) -> bool {
        if self.start < self.end {
            (self.start..self.end).contains(&minute)
        } else {
            minute >= self.start || minute < self.end
        }
    }

    /// L'instant tombe-t-il dans le silence, en heure de Paris ?
    pub fn covers(self, now: DbTime) -> bool {
        let local = now.paris();
        self.contains(local.hour() as u16 * 60 + local.minute() as u16)
    }

    /// « 23:00 → 07:30 ».
    pub fn label(self) -> String {
        format!("{} → {}", clock(self.start), clock(self.end))
    }
}

/// « 07:30 » à partir de minutes depuis minuit.
pub fn clock(minutes: u16) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// « 7:30 », « 07:30 » ou « 7h30 » → minutes depuis minuit.
pub fn parse_clock(raw: &str) -> Option<u16> {
    let (hours, minutes) = raw.trim().split_once([':', 'h', 'H'])?;
    if hours.is_empty() || hours.len() > 2 || minutes.len() != 2 {
        return None;
    }
    let (hours, minutes): (u16, u16) = (hours.parse().ok()?, minutes.parse().ok()?);
    (hours < 24 && minutes < 60).then_some(hours * 60 + minutes)
}

/// Comment prévenir une personne d'une notification `kind` à l'instant `now`.
///
/// `choice` : son réglage ; `default` : celui du staff ; à défaut, le défaut
/// d'usine. Un type imposé part toujours en message privé ; sinon, rien pendant
/// les heures de silence.
pub fn decide(
    kind: Kind,
    choice: Option<Delivery>,
    default: Option<Delivery>,
    quiet: Option<QuietHours>,
    now: DbTime,
) -> Delivery {
    if kind.imposed() {
        return Delivery::Dm;
    }
    let delivery = choice.or(default).unwrap_or_else(|| kind.factory_default());
    if quiet.is_some_and(|quiet| quiet.covers(now)) { Delivery::Off } else { delivery }
}

/// Réglages d'un serveur pour un type : défaut du staff, choix et silences des membres.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    pub default: Option<Delivery>,
    pub choices: HashMap<String, Delivery>,
    pub quiet: HashMap<String, QuietHours>,
}

/// Qui prévenir, et comment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub dm: Vec<String>,
    pub mention: Vec<String>,
}

impl Plan {
    /// Toutes les personnes prévenues, d'une façon ou d'une autre.
    pub fn reached(&self) -> Vec<String> {
        let mut all: Vec<String> = self.dm.iter().chain(&self.mention).cloned().collect();
        all.sort();
        all
    }
}

/// Répartit les destinataires d'une notification. `can_mention` : la
/// notification a un salon où mentionner ; sans salon, la mention devient un
/// message privé (la personne a demandé à être prévenue).
pub fn plan(kind: Kind, users: &[String], rules: &Rules, now: DbTime, can_mention: bool) -> Plan {
    let mut plan = Plan::default();
    let mut seen = std::collections::HashSet::new();
    for user in users.iter().filter(|user| seen.insert(user.as_str())) {
        let delivery =
            decide(kind, rules.choices.get(user).copied(), rules.default, rules.quiet.get(user).copied(), now);
        match delivery {
            Delivery::Mention if can_mention => plan.mention.push(user.clone()),
            Delivery::Dm | Delivery::Mention => plan.dm.push(user.clone()),
            Delivery::Off => {}
        }
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::time::paris;

    fn at(hour: i8, minute: i8) -> DbTime {
        paris(2026, 12, 5, hour, minute, 0)
    }

    #[test]
    fn a_member_choice_beats_the_staff_default_which_beats_the_factory() {
        let now = at(15, 0);
        assert_eq!(decide(Kind::RaidAlert, None, None, None, now), Delivery::Dm);
        assert_eq!(decide(Kind::CycleReminder, None, None, None, now), Delivery::Off);
        assert_eq!(decide(Kind::RaidAlert, None, Some(Delivery::Mention), None, now), Delivery::Mention);
        assert_eq!(decide(Kind::RaidAlert, Some(Delivery::Off), Some(Delivery::Mention), None, now), Delivery::Off);
    }

    #[test]
    fn quiet_hours_silence_everything_but_imposed_reminders() {
        let night = QuietHours::parse("23:00", "07:30").unwrap();
        assert_eq!(decide(Kind::RaidAlert, Some(Delivery::Dm), None, Some(night), at(2, 0)), Delivery::Off);
        assert_eq!(decide(Kind::RaidAlert, Some(Delivery::Dm), None, Some(night), at(7, 30)), Delivery::Dm);
        assert_eq!(decide(Kind::RaidAlert, Some(Delivery::Dm), None, Some(night), at(22, 59)), Delivery::Dm);
        assert_eq!(decide(Kind::RaidAlert, Some(Delivery::Mention), None, Some(night), at(23, 0)), Delivery::Off);
        // Rappel d'op : imposé, en message privé, quels que soient réglage et silence.
        assert_eq!(
            decide(Kind::OpReminder, Some(Delivery::Off), Some(Delivery::Off), Some(night), at(2, 0)),
            Delivery::Dm
        );
    }

    #[test]
    fn quiet_hours_read_paris_time_in_summer_too() {
        let lunch = QuietHours::parse("12:00", "14:00").unwrap();
        assert!(lunch.covers(paris(2026, 7, 14, 12, 30, 0)));
        assert!(!lunch.covers(crate::util::time::utc(2026, 7, 14, 12, 30, 0)), "12:30 UTC = 14:30 à Paris");
        assert!(lunch.contains(12 * 60) && !lunch.contains(14 * 60) && !lunch.contains(11 * 60 + 59));
    }

    #[test]
    fn quiet_hours_are_typed_as_paris_clock_times() {
        assert_eq!(QuietHours::parse("7h30", " 23:05 "), Ok(QuietHours { start: 450, end: 1385 }));
        assert_eq!(QuietHours::parse("23:00", "07:30").unwrap().label(), "23:00 → 07:30");
        for (start, end) in [("24:00", "07:00"), ("23:60", "07:00"), ("23", "07:00"), ("", "07:00"), ("123:00", "1:00")]
        {
            assert!(QuietHours::parse(start, end).unwrap_err().contains("HH:MM"), "{start} {end}");
        }
        assert!(QuietHours::parse("08:00", "8h00").unwrap_err().contains("différer"));
        assert_eq!(QuietHours::new(0, 1440), None);
    }

    #[test]
    fn a_plan_splits_recipients_and_turns_mentions_into_dms_without_a_channel() {
        let users: Vec<String> = ["a", "b", "c", "d", "a"].iter().map(|u| (*u).to_owned()).collect();
        let rules = Rules {
            default: Some(Delivery::Mention),
            choices: HashMap::from([("b".to_owned(), Delivery::Dm), ("c".to_owned(), Delivery::Off)]),
            quiet: HashMap::from([("d".to_owned(), QuietHours::parse("14:00", "16:00").unwrap())]),
        };
        let plan = plan(Kind::RaidAlert, &users, &rules, at(15, 0), true);
        assert_eq!(plan, Plan { dm: vec!["b".to_owned()], mention: vec!["a".to_owned()] });
        assert_eq!(plan.reached(), ["a", "b"]);
        let without_channel = super::plan(Kind::RaidAlert, &users, &rules, at(15, 0), false);
        assert_eq!(without_channel.dm, ["a", "b"]);
        assert!(without_channel.mention.is_empty());
        assert_eq!(super::plan(Kind::RaidAlert, &[], &rules, at(15, 0), true), Plan::default());
    }

    #[test]
    fn only_adjustable_kinds_can_be_set_and_the_source_is_explained() {
        assert_eq!(adjustable_kind(" raid "), Ok(Kind::RaidAlert));
        assert_eq!(adjustable_kind("rappel_op"), Err(IMPOSED.to_owned()));
        assert_eq!(adjustable_kind("sms"), Err(UNKNOWN_KIND.to_owned()));
        assert_eq!(effective(Kind::OpReminder, Some(Delivery::Off), None), (Delivery::Dm, Source::Imposed));
        assert_eq!(
            effective(Kind::RaidAlert, Some(Delivery::Off), Some(Delivery::Dm)),
            (Delivery::Off, Source::Choice)
        );
        assert_eq!(effective(Kind::RaidAlert, None, Some(Delivery::Mention)), (Delivery::Mention, Source::Staff));
        assert_eq!(effective(Kind::CycleReminder, None, None), (Delivery::Off, Source::Factory));
    }

    #[test]
    fn timer_and_mates_notifications_follow_each_member_preference() {
        let users = ["dm", "off", "mention", "quiet", "neutre"].map(str::to_owned);
        let rules = Rules {
            default: None,
            choices: HashMap::from([
                ("dm".to_owned(), Delivery::Dm),
                ("off".to_owned(), Delivery::Off),
                ("mention".to_owned(), Delivery::Mention),
            ]),
            quiet: HashMap::from([("quiet".to_owned(), QuietHours::parse("12:00", "18:00").unwrap())]),
        };
        // Minuteur : pas de salon, la mention devient un message privé ; défaut d'usine : message privé.
        let timer = plan(Kind::ProductionTimer, &users, &rules, at(15, 0), false);
        assert_eq!(timer, Plan { dm: vec!["dm".into(), "mention".into(), "neutre".into()], mention: vec![] });
        // Mates : salon des recherches ; défaut d'usine : mention.
        let mates = plan(Kind::MatesSearch, &users, &rules, at(15, 0), true);
        assert_eq!(mates, Plan { dm: vec!["dm".into()], mention: vec!["mention".into(), "neutre".into()] });
        // Le défaut du staff passe avant le défaut d'usine, après le choix du membre.
        let staff = Rules { default: Some(Delivery::Off), ..rules };
        let mates = plan(Kind::MatesSearch, &users, &staff, at(19, 0), true);
        assert_eq!(mates, Plan { dm: vec!["dm".into()], mention: vec!["mention".into()] });
    }

    #[test]
    fn kinds_and_deliveries_have_stable_codes_and_fit_discord_choices() {
        let codes: Vec<&str> = Kind::ALL.iter().map(|k| k.code()).collect();
        assert_eq!(codes, ["raid", "equipe_en_jeu", "rappel_wipe", "rappel_op", "minuteur", "mates"]);
        for kind in Kind::ALL {
            assert_eq!(Kind::from_code(kind.code()), Some(kind));
            assert!(kind.label().chars().count() <= 100);
        }
        // Rappels d'op imposés ; tous les types sont branchés (minuteurs et mates compris).
        let adjustable: Vec<Kind> = Kind::adjustable().collect();
        assert_eq!(
            adjustable,
            [Kind::RaidAlert, Kind::TeamOnline, Kind::CycleReminder, Kind::ProductionTimer, Kind::MatesSearch]
        );
        assert_eq!(Kind::shown().count(), Kind::ALL.len());
        assert_eq!(adjustable_kind("minuteur"), Ok(Kind::ProductionTimer));
        assert_eq!(adjustable_kind("mates"), Ok(Kind::MatesSearch));
        assert_eq!(adjustable_kind("sms"), Err(UNKNOWN_KIND.to_owned()));
        for delivery in Delivery::ALL {
            assert_eq!(Delivery::from_code(delivery.code()), Some(delivery));
        }
        assert_eq!(Delivery::from_code("sms"), None);
    }
}
