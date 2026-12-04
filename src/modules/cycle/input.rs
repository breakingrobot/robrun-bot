//! Saisies du cycle : dates en heure de Paris, nom du serveur de jeu, et choix
//! de l'ouverture et du wipe d'après ce qui a été saisi.

use super::estimate::Estimate;
use super::service::WipeSource;
use super::{CYCLE_DAYS, running_week};
use crate::util::time::{DbTime, parse_event_date};

/// Longueur maximale du nom d'un serveur de jeu (deux mots dans le jeu).
pub const NAME_MAX: usize = 40;

/// Format attendu des dates, rappelé dans les messages d'erreur.
pub const MOMENT_FORMAT: &str = "JJ/MM/AAAA HH:MM";

/// Saisie refusée, avec ce qu'il faut corriger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputError {
    /// Identifiant de serveur de jeu illisible (saisie d'origine).
    ServerId(String),
    /// Date illisible (nom du champ, saisie d'origine).
    Moment(&'static str, String),
    WipeBeforeOpening,
    WipePassed,
}

impl InputError {
    pub fn message(&self) -> String {
        match self {
            Self::ServerId(raw) => {
                format!("« {raw} » n'est pas un identifiant de serveur de jeu : écris-le comme `EU-0 1810`.")
            }
            Self::Moment(field, raw) => {
                format!("{field} « {raw} » illisible : écris la date et l'heure de Paris, `{MOMENT_FORMAT}`.")
            }
            Self::WipeBeforeOpening => "Le wipe doit venir après l'ouverture du serveur de jeu.".to_owned(),
            Self::WipePassed => "Ce wipe est déjà passé : vérifie la date saisie.".to_owned(),
        }
    }
}

/// Identifiant de serveur de jeu saisi, sous sa forme canonique.
pub fn server_id(raw: &str) -> Result<String, InputError> {
    super::normalize_server_id(raw).ok_or_else(|| InputError::ServerId(raw.trim().to_owned()))
}

/// Nom facultatif d'un serveur de jeu : vide, il n'y en a pas.
pub fn server_name(raw: Option<&str>) -> Option<String> {
    let name = raw.map(str::trim).filter(|name| !name.is_empty())?;
    Some(name.chars().take(NAME_MAX).collect())
}

/// Date et heure de Paris (`JJ/MM/AAAA HH:MM`) ; `Ok(None)` si rien n'est saisi.
pub fn moment(field: &'static str, raw: Option<&str>) -> Result<Option<DbTime>, InputError> {
    let Some(raw) = raw.map(str::trim).filter(|raw| !raw.is_empty()) else {
        return Ok(None);
    };
    let mut parts = raw.split_whitespace().filter(|part| !part.eq_ignore_ascii_case("à"));
    let parsed = match (parts.next(), parts.next(), parts.next()) {
        (Some(date), Some(time), None) => parse_event_date(date, time),
        _ => None,
    };
    parsed.map(Some).ok_or_else(|| InputError::Moment(field, raw.to_owned()))
}

/// Ouverture et wipe retenus, et d'où vient le wipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Schedule {
    pub opened: DbTime,
    pub wipe: DbTime,
    pub source: WipeSource,
}

/// Ce que permet la saisie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Ready(Schedule),
    /// Ni ouverture ni wipe saisis : il faut l'estimation de ROB RUN Status.
    AskEstimate,
}

/// Choisit l'ouverture et le wipe d'après la saisie : wipe saisi (« manuel »),
/// sinon ouverture saisie + 7 jours (« calcul »), sinon l'estimation.
pub fn choose(opened: Option<DbTime>, wipe: Option<DbTime>, now: DbTime) -> Result<Choice, InputError> {
    let schedule = match (opened, wipe) {
        (None, None) => return Ok(Choice::AskEstimate),
        // Le serveur rouvre à chaque wipe : une ouverture ancienne désigne la semaine en cours.
        (Some(opened), None) => {
            let (opened, wipe) = running_week(opened, now);
            Schedule { opened, wipe, source: WipeSource::Computed }
        }
        (opened, Some(wipe)) => {
            let opened = opened.unwrap_or(DbTime(wipe.0 - chrono::Duration::days(CYCLE_DAYS)));
            if wipe <= opened {
                return Err(InputError::WipeBeforeOpening);
            }
            Schedule { opened, wipe, source: WipeSource::Manual }
        }
    };
    if schedule.wipe <= now {
        return Err(InputError::WipePassed);
    }
    Ok(Choice::Ready(schedule))
}

/// Ouverture et wipe d'après ROB RUN Status. Un wipe annoncé déjà passé
/// désigne la semaine en cours.
pub fn from_estimate(estimate: Estimate, now: DbTime) -> Schedule {
    let (opened, wipe) =
        if estimate.wipe > now { (estimate.opened, estimate.wipe) } else { running_week(estimate.opened, now) };
    Schedule { opened, wipe, source: WipeSource::Estimate }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone as _;

    fn utc(day: u32, hour: u32) -> DbTime {
        DbTime(chrono::Utc.with_ymd_and_hms(2026, 12, day, hour, 0, 0).unwrap())
    }

    #[test]
    fn dates_are_read_in_paris_time() {
        // Décembre : Paris est à UTC+1.
        assert_eq!(moment("Ouverture", Some("01/12/2026 18:00")), Ok(Some(utc(1, 17))));
        assert_eq!(moment("Ouverture", Some(" 1/12/2026 à 18h00 ")), Ok(Some(utc(1, 17))));
        assert_eq!(moment("Ouverture", None), Ok(None));
        assert_eq!(moment("Ouverture", Some("  ")), Ok(None));
        for raw in ["01/12/2026", "18:00", "31/02/2026 18:00", "demain soir", "01/12/2026 18:00 x"] {
            assert_eq!(moment("Wipe", Some(raw)), Err(InputError::Moment("Wipe", raw.to_owned())), "{raw}");
        }
        assert!(InputError::Moment("Wipe", "x".into()).message().contains(MOMENT_FORMAT));
    }

    #[test]
    fn server_ids_and_names_are_cleaned() {
        assert_eq!(server_id("eu-01810"), Ok("EU-0 1810".to_owned()));
        assert_eq!(server_id(" Burning Peak "), Err(InputError::ServerId("Burning Peak".to_owned())));
        assert_eq!(server_name(Some("  Burning Peak ")).as_deref(), Some("Burning Peak"));
        assert_eq!(server_name(Some("  ")), None);
        assert_eq!(server_name(None), None);
        assert_eq!(server_name(Some(&"x".repeat(80))).map(|n| n.len()), Some(NAME_MAX));
    }

    #[test]
    fn nothing_typed_asks_rob_run_status() {
        assert_eq!(choose(None, None, utc(3, 9)), Ok(Choice::AskEstimate));
    }

    #[test]
    fn a_typed_opening_gives_the_wipe_seven_days_later() {
        let expected = Schedule { opened: utc(1, 17), wipe: utc(8, 17), source: WipeSource::Computed };
        assert_eq!(choose(Some(utc(1, 17)), None, utc(3, 9)), Ok(Choice::Ready(expected)));
        // Ouverture de la semaine dernière : le serveur a rouvert à son wipe.
        let rolled = Schedule { opened: utc(8, 17), wipe: utc(15, 17), source: WipeSource::Computed };
        assert_eq!(choose(Some(utc(1, 17)), None, utc(10, 9)), Ok(Choice::Ready(rolled)));
    }

    #[test]
    fn a_typed_wipe_wins() {
        let manual = |opened| Schedule { opened, wipe: utc(9, 20), source: WipeSource::Manual };
        // Wipe seul : l'ouverture est 7 jours plus tôt.
        assert_eq!(choose(None, Some(utc(9, 20)), utc(3, 9)), Ok(Choice::Ready(manual(utc(2, 20)))));
        // Les deux : gardés tels quels.
        assert_eq!(choose(Some(utc(1, 17)), Some(utc(9, 20)), utc(3, 9)), Ok(Choice::Ready(manual(utc(1, 17)))));
        assert_eq!(choose(Some(utc(9, 20)), Some(utc(9, 20)), utc(3, 9)), Err(InputError::WipeBeforeOpening));
        assert_eq!(choose(None, Some(utc(3, 9)), utc(3, 9)), Err(InputError::WipePassed));
    }

    #[test]
    fn an_estimate_is_brought_to_the_running_week() {
        let estimate = Estimate { opened: utc(1, 17), wipe: utc(8, 18), exact: true };
        // Wipe à venir : l'estimation telle quelle.
        let schedule = from_estimate(estimate, utc(3, 9));
        assert_eq!((schedule.opened, schedule.wipe, schedule.source), (utc(1, 17), utc(8, 18), WipeSource::Estimate));
        // Wipe annoncé passé : la semaine en cours.
        let schedule = from_estimate(estimate, utc(9, 9));
        assert_eq!((schedule.opened, schedule.wipe), (utc(8, 17), utc(15, 17)));
    }
}
