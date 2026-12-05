//! Alerte raid : chaque équipe du cycle déclare sa base une fois ; en un clic,
//! un membre lance l'alerte. Les défenseurs (rôle « Défense ») vus en jeu sont
//! prévenus d'abord ; sans « J'arrive » au bout de 60 secondes, tout le rôle
//! est appelé. Vocal de défense, clôture avec issue et clan attaquant, délai
//! anti-abus et historique.
//!
//! Ce fichier tient les règles pures (saisie d'une base, anti-abus, étapes de
//! la tâche de fond) ; la base, Discord et le site sont dans les sous-modules.

pub mod actions;
pub mod commands;
pub mod config;
pub mod cron;
pub mod interactions;
pub mod publish;
pub mod service;
pub mod views;

use crate::{modules::permissions::Roles, util::time::DbTime};
use jiff::SignedDuration;
use std::collections::HashSet;

/// Districts de la carte, colonies par district (voir `docs/recherche-rob-run.md`).
pub const DISTRICTS: i64 = 10;
pub const COLONIES: i64 = 51;
/// Numéro de terrain : texte libre, court.
pub const PLOT_MAX: usize = 20;
/// Délai sans « J'arrive » avant l'appel à tout le rôle Défense.
pub const ESCALATION_SECONDS: i64 = 60;
/// Une alerte sans clôture est close d'office au bout de ce délai.
pub const AUTO_CLOSE_HOURS: i64 = 2;
/// Après sa clôture, la suppression du vocal est retentée pendant ce délai.
pub const VOICE_RETRY_HOURS: i64 = 1;
/// Bornes des réglages anti-abus (`/config raid`).
pub const COOLDOWN_MAX_MINUTES: i64 = 60;
pub const HOURLY_LIMIT_MAX: i64 = 20;
/// Clan attaquant saisi à la clôture.
pub const ATTACKER_MAX: usize = 60;

/// Emplacement d'une base : district, colonie, terrain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    pub district: i64,
    pub colony: i64,
    pub plot: String,
}

impl Spot {
    pub fn label(&self) -> String {
        format!("District {} · colonie {} · terrain {}", self.district, self.colony, self.plot)
    }
}

/// Vérifie une saisie de base.
pub fn parse_spot(district: i64, colony: i64, plot: &str) -> Result<Spot, String> {
    if !(1..=DISTRICTS).contains(&district) {
        return Err(format!("Le district va de 1 à {DISTRICTS}."));
    }
    if !(1..=COLONIES).contains(&colony) {
        return Err(format!("La colonie va de 1 à {COLONIES}."));
    }
    let plot = plot.trim();
    if plot.is_empty() || plot.chars().count() > PLOT_MAX {
        return Err(format!("Indique le terrain ({PLOT_MAX} caractères au plus)."));
    }
    Ok(Spot { district, colony, plot: plot.to_owned() })
}

/// Issue d'une alerte close à la main.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Repousse,
    Raidee,
    FausseAlerte,
}

impl Outcome {
    pub const ALL: [Self; 3] = [Self::Repousse, Self::Raidee, Self::FausseAlerte];

    pub fn code(self) -> &'static str {
        match self {
            Self::Repousse => "REPOUSSE",
            Self::Raidee => "RAIDEE",
            Self::FausseAlerte => "FAUSSE_ALERTE",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|outcome| outcome.code().eq_ignore_ascii_case(code))
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Repousse => "Repoussé",
            Self::Raidee => "Base raidée",
            Self::FausseAlerte => "Fausse alerte",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Self::Repousse => "🛡️",
            Self::Raidee => "💥",
            Self::FausseAlerte => "🙃",
        }
    }
}

/// Réglages anti-abus d'un serveur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub base_cooldown_minutes: i64,
    pub hourly_limit: i64,
}

impl Default for Limits {
    fn default() -> Self {
        Self { base_cooldown_minutes: 5, hourly_limit: 3 }
    }
}

/// Ce que la base sait de la base visée et de la personne qui alerte.
#[derive(Clone, Debug, Default)]
pub struct Recent {
    /// Une alerte est ouverte sur cette base.
    pub base_open: bool,
    /// Dernière clôture d'une alerte sur cette base.
    pub base_closed_at: Option<DbTime>,
    /// Alertes lancées par la personne depuis une heure.
    pub raised_last_hour: Vec<DbTime>,
}

/// Délai anti-abus. `bypass` : le staff (`raid.gerer`) passe outre les délais,
/// jamais une alerte déjà ouverte sur la même base.
pub fn may_raise(limits: Limits, recent: &Recent, bypass: bool, now: DbTime) -> Result<(), String> {
    if recent.base_open {
        return Err("Une alerte est déjà en cours sur cette base : rejoins-la avec « J'arrive ».".to_owned());
    }
    if bypass {
        return Ok(());
    }
    if let Some(closed) = recent.base_closed_at {
        let free = closed.0 + SignedDuration::from_mins(limits.base_cooldown_minutes);
        if now.0 < free {
            return Err(format!(
                "Cette base sort d'une alerte : nouvelle alerte possible <t:{}:R>. Un Lieutenant peut passer outre.",
                free.as_second()
            ));
        }
    }
    let hour_ago = now.0 - SignedDuration::from_hours(1);
    let mut recent_raises: Vec<_> = recent.raised_last_hour.iter().filter(|at| at.0 > hour_ago).collect();
    if i64::try_from(recent_raises.len()).unwrap_or(i64::MAX) >= limits.hourly_limit {
        recent_raises.sort();
        let free = recent_raises.first().map_or(now.0, |oldest| oldest.0 + SignedDuration::from_hours(1));
        return Err(format!(
            "Tu as lancé {} alertes en une heure : nouvelle alerte possible <t:{}:R>, ou demande à un Lieutenant.",
            recent_raises.len(),
            free.as_second()
        ));
    }
    Ok(())
}

/// Étape de la tâche de fond pour une alerte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Personne n'a répondu « J'arrive » : appel à tout le rôle Défense.
    Escalate,
    /// Alerte oubliée : close d'office.
    AutoClose,
    /// Alerte close dont le vocal est encore là.
    RemoveVoice,
}

/// État d'une alerte vu par la tâche de fond.
#[derive(Clone, Copy, Debug)]
pub struct Watch {
    pub raised_at: DbTime,
    pub escalated_at: Option<DbTime>,
    pub responders: usize,
    pub closed_at: Option<DbTime>,
    pub has_voice: bool,
}

/// Étapes dues à `now`.
pub fn plan(watch: &Watch, now: DbTime) -> Vec<Step> {
    if watch.closed_at.is_some() {
        return if watch.has_voice { vec![Step::RemoveVoice] } else { Vec::new() };
    }
    if now.0 >= watch.raised_at.0 + SignedDuration::from_hours(AUTO_CLOSE_HOURS) {
        return vec![Step::AutoClose];
    }
    let silent = watch.responders == 0 && watch.escalated_at.is_none();
    if silent && now.0 >= watch.raised_at.0 + SignedDuration::from_secs(ESCALATION_SECONDS) {
        return vec![Step::Escalate];
    }
    Vec::new()
}

/// La suppression du vocal a échoué assez longtemps : on l'oublie.
pub fn voice_removal_given_up(closed_at: DbTime, now: DbTime) -> bool {
    now.0 >= closed_at.0 + SignedDuration::from_hours(VOICE_RETRY_HOURS)
}

/// Porteurs du rôle Défense (identifiant, rôles) qui sont du clan : quelqu'un
/// qui a perdu le rôle membre ne reçoit plus l'emplacement des bases.
pub fn clan_defenders(holders: Vec<(String, Vec<String>)>, roles: &Roles) -> Vec<String> {
    holders.into_iter().filter(|(_, held)| roles.in_group(held)).map(|(user, _)| user).collect()
}

/// Premiers prévenus : porteurs du rôle Défense vus en jeu, sauf qui alerte.
pub fn first_wave(defenders: &[String], in_game: &HashSet<String>, raiser: &str) -> Vec<String> {
    let mut wave: Vec<String> =
        defenders.iter().filter(|user| in_game.contains(*user) && user.as_str() != raiser).cloned().collect();
    wave.sort();
    wave.dedup();
    wave
}

/// Peut clore : qui a lancé l'alerte, un défenseur qui a répondu, ou le staff.
pub fn may_close(user: &str, raiser: &str, responders: &[String], manager: bool) -> bool {
    manager || user == raiser || responders.iter().any(|responder| responder == user)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hour: i8, minute: i8, second: i8) -> DbTime {
        crate::util::time::utc(2026, 12, 5, hour, minute, second)
    }

    #[test]
    fn a_base_is_a_district_a_colony_and_a_free_plot() {
        let spot = parse_spot(3, 12, " 7B ").unwrap();
        assert_eq!(spot.label(), "District 3 · colonie 12 · terrain 7B");
        assert_eq!(parse_spot(0, 12, "7").unwrap_err(), "Le district va de 1 à 10.");
        assert_eq!(parse_spot(3, 52, "7").unwrap_err(), "La colonie va de 1 à 51.");
        assert!(parse_spot(3, 12, "  ").is_err());
        assert!(parse_spot(3, 12, &"x".repeat(21)).is_err());
    }

    #[test]
    fn outcomes_round_trip_through_their_code() {
        for outcome in Outcome::ALL {
            assert_eq!(Outcome::from_code(outcome.code()), Some(outcome));
        }
        assert_eq!(Outcome::from_code("fausse_alerte"), Some(Outcome::FausseAlerte));
        assert_eq!(Outcome::from_code("perdu"), None);
    }

    #[test]
    fn a_base_under_alert_or_just_closed_cannot_be_alerted_again() {
        let now = at(20, 0, 0);
        let open = Recent { base_open: true, ..Recent::default() };
        let refused = may_raise(Limits::default(), &open, true, now).unwrap_err();
        assert!(refused.contains("déjà en cours"), "{refused}");
        let closed = Recent { base_closed_at: Some(at(19, 57, 0)), ..Recent::default() };
        let refused = may_raise(Limits::default(), &closed, false, now).unwrap_err();
        assert!(refused.contains(&format!("<t:{}:R>", at(20, 2, 0).unix())), "{refused}");
        assert_eq!(may_raise(Limits::default(), &closed, true, now), Ok(()), "le staff passe outre");
        let old = Recent { base_closed_at: Some(at(19, 55, 0)), ..Recent::default() };
        assert_eq!(may_raise(Limits::default(), &old, false, now), Ok(()));
    }

    #[test]
    fn a_person_raises_three_alerts_an_hour_at_most() {
        let now = at(20, 0, 0);
        let two = Recent { raised_last_hour: vec![at(19, 10, 0), at(19, 40, 0)], ..Recent::default() };
        assert_eq!(may_raise(Limits::default(), &two, false, now), Ok(()));
        let three = Recent { raised_last_hour: vec![at(19, 40, 0), at(19, 10, 0), at(19, 50, 0)], ..Recent::default() };
        let refused = may_raise(Limits::default(), &three, false, now).unwrap_err();
        // La plus ancienne sort de l'heure à 20 h 10.
        assert!(refused.contains(&format!("<t:{}:R>", at(20, 10, 0).unix())), "{refused}");
        assert_eq!(may_raise(Limits::default(), &three, true, now), Ok(()));
        let loose = Limits { base_cooldown_minutes: 0, hourly_limit: 5 };
        assert_eq!(may_raise(loose, &three, false, now), Ok(()));
    }

    fn watch(raised: DbTime) -> Watch {
        Watch { raised_at: raised, escalated_at: None, responders: 0, closed_at: None, has_voice: false }
    }

    #[test]
    fn without_any_answer_the_whole_role_is_called_after_a_minute() {
        let raised = at(20, 0, 0);
        assert_eq!(plan(&watch(raised), at(20, 0, 59)), vec![]);
        assert_eq!(plan(&watch(raised), at(20, 1, 0)), vec![Step::Escalate]);
        let answered = Watch { responders: 1, ..watch(raised) };
        assert_eq!(plan(&answered, at(20, 5, 0)), vec![]);
        let called = Watch { escalated_at: Some(at(20, 1, 0)), ..watch(raised) };
        assert_eq!(plan(&called, at(20, 5, 0)), vec![]);
    }

    #[test]
    fn a_forgotten_alert_closes_itself_and_its_voice_goes_away() {
        let raised = at(20, 0, 0);
        let answered = Watch { responders: 2, has_voice: true, ..watch(raised) };
        assert_eq!(plan(&answered, at(21, 59, 0)), vec![]);
        assert_eq!(plan(&answered, at(22, 0, 0)), vec![Step::AutoClose]);
        let closed = Watch { closed_at: Some(at(20, 30, 0)), ..answered };
        assert_eq!(plan(&closed, at(20, 31, 0)), vec![Step::RemoveVoice]);
        let gone = Watch { has_voice: false, ..closed };
        assert_eq!(plan(&gone, at(20, 31, 0)), vec![]);
        assert!(!voice_removal_given_up(at(20, 30, 0), at(21, 29, 0)));
        assert!(voice_removal_given_up(at(20, 30, 0), at(21, 30, 0)));
    }

    #[test]
    fn defenders_in_game_are_warned_first_but_not_the_one_who_raised() {
        let defenders = ["u1", "u2", "u3", "u4"].map(str::to_owned);
        let in_game: HashSet<String> = ["u2", "u3", "u9"].map(str::to_owned).into();
        assert_eq!(first_wave(&defenders, &in_game, "u3"), vec!["u2".to_owned()]);
        assert!(first_wave(&defenders, &HashSet::new(), "u1").is_empty());
    }

    #[test]
    fn only_clan_members_with_the_defense_role_are_warned() {
        let roles = Roles { member: Some("soldat".into()), grade: Some("lieutenant".into()), lead: None };
        let holders = vec![
            ("u1".to_owned(), vec!["defense".to_owned(), "soldat".to_owned()]),
            ("u2".to_owned(), vec!["defense".to_owned(), "lieutenant".to_owned()]),
            // Rôle membre retiré, rôle Défense oublié : ne reçoit plus l'emplacement des bases.
            ("u3".to_owned(), vec!["defense".to_owned()]),
        ];
        assert_eq!(clan_defenders(holders, &roles), ["u1", "u2"]);
    }

    #[test]
    fn the_raiser_a_responder_or_the_staff_may_close() {
        let responders = ["u2".to_owned()];
        assert!(may_close("u1", "u1", &responders, false));
        assert!(may_close("u2", "u1", &responders, false));
        assert!(may_close("u9", "u1", &responders, true));
        assert!(!may_close("u9", "u1", &responders, false));
    }
}
