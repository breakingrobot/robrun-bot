//! Cycle : les 7 jours du clan sur un serveur de jeu, de son arrivée au wipe.
//!
//! Le wipe de ROB RUN n'a pas de jour fixe : chaque serveur de jeu est effacé
//! 7 jours après sa propre ouverture. Le clan déclare donc le serveur où il
//! joue, et tout le reste (compte à rebours, rappels, bilan) en découle.

pub mod commands;
pub mod config;
pub mod cron;
pub mod estimate;
pub mod input;
pub mod interactions;
pub mod limiter;
pub mod notice;
pub mod panel;
pub mod service;
pub mod summary;

use crate::util::time::DbTime;

/// Régions des serveurs de jeu.
const REGIONS: [&str; 2] = ["EU", "US"];

/// Met un identifiant de serveur de jeu sous sa forme canonique `EU-0 1810`,
/// quelle que soit la façon dont il a été saisi (`eu-01810`, `EU 0 1810`…).
pub fn normalize_server_id(raw: &str) -> Option<String> {
    let compact: String = raw.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_uppercase();
    let region = REGIONS.into_iter().find(|region| compact.starts_with(region))?;
    // Après la région : le « 0 » fixe, puis quatre chiffres.
    let digits = compact[region.len()..].strip_prefix('0')?;
    (digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_digit())).then(|| format!("{region}-0 {digits}"))
}

/// Durée de vie d'un serveur de jeu.
pub const CYCLE_DAYS: i64 = 7;

/// Wipe d'un serveur de jeu ouvert à `opened`.
pub fn wipe_after(opened: DbTime) -> DbTime {
    DbTime(opened.0 + chrono::Duration::days(CYCLE_DAYS))
}

/// Ouverture et wipe de la semaine en cours à `now`, pour un serveur de jeu
/// ouvert à `opened`. Le serveur rouvre à chaque wipe : une ouverture ancienne
/// est avancée par pas de 7 jours.
pub fn running_week(opened: DbTime, now: DbTime) -> (DbTime, DbTime) {
    let elapsed_weeks = (now.0 - opened.0).num_days().div_euclid(CYCLE_DAYS).max(0);
    let opened = DbTime(opened.0 + chrono::Duration::days(elapsed_weeks * CYCLE_DAYS));
    (opened, wipe_after(opened))
}

/// Jour du cycle (1 à 7) à l'instant `now` ; `None` avant l'ouverture ou une
/// fois le wipe passé. Un wipe repoussé prolonge le jour 7.
pub fn day_of(opened: DbTime, wipe: DbTime, now: DbTime) -> Option<u8> {
    if now < opened || now >= wipe {
        return None;
    }
    let day = (now.0 - opened.0).num_days() + 1;
    Some(day.clamp(1, CYCLE_DAYS) as u8)
}

/// Argent qui vaut un an de prison au wipe.
pub const JAIL_YEAR_COST: i64 = 500_000;
/// Peine maximale par serveur de jeu et par jour.
pub const JAIL_YEARS_MAX: u32 = 40;

/// Années de prison pour l'argent détenu au wipe.
pub fn jail_years(money: i64) -> u32 {
    (money.max(0) / JAIL_YEAR_COST).min(i64::from(JAIL_YEARS_MAX)) as u32
}

/// Rappel de wipe à envoyer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reminder {
    /// La veille : 24 h avant le wipe.
    Day,
    /// La dernière heure.
    Hour,
}

impl Reminder {
    /// Avance du rappel sur le wipe.
    pub fn lead(self) -> chrono::Duration {
        match self {
            Self::Day => chrono::Duration::hours(24),
            Self::Hour => chrono::Duration::hours(1),
        }
    }
}

/// Rappel à envoyer à l'instant `now`, selon ceux déjà partis. Un rappel de la
/// veille manqué (bot arrêté) n'est pas rattrapé dans la dernière heure.
pub fn reminder_due(wipe: DbTime, now: DbTime, day_sent: bool, hour_sent: bool) -> Option<Reminder> {
    let left = wipe.0 - now.0;
    if left <= chrono::Duration::zero() {
        None
    } else if left <= Reminder::Hour.lead() {
        (!hour_sent).then_some(Reminder::Hour)
    } else if left <= Reminder::Day.lead() {
        (!day_sent).then_some(Reminder::Day)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_ids_are_read_however_they_are_typed() {
        for raw in ["EU-0 1810", "eu-0 1810", "EU-01810", " eu-0  1810 ", "EU 0 1810", "eu01810"] {
            assert_eq!(normalize_server_id(raw).as_deref(), Some("EU-0 1810"), "{raw}");
        }
        assert_eq!(normalize_server_id("us-03324").as_deref(), Some("US-0 3324"));
        for raw in ["", "1810", "EU-0", "EU-0 181", "EU-0 18100", "FR-0 1810", "Burning Peak"] {
            assert_eq!(normalize_server_id(raw), None, "{raw}");
        }
    }

    fn at(day: u32, hour: u32) -> DbTime {
        use chrono::TimeZone as _;
        DbTime(chrono::Utc.with_ymd_and_hms(2026, 12, day, hour, 0, 0).unwrap())
    }

    #[test]
    fn a_server_wipes_seven_days_after_it_opened() {
        // Ouvert le 1er décembre à 17 h UTC : wipe le 8 à 17 h.
        assert_eq!(wipe_after(at(1, 17)), at(8, 17));
    }

    #[test]
    fn the_cycle_day_counts_from_the_opening() {
        let (opened, wipe) = (at(1, 17), at(8, 17));
        assert_eq!(day_of(opened, wipe, at(1, 17)), Some(1));
        assert_eq!(day_of(opened, wipe, at(2, 16)), Some(1));
        assert_eq!(day_of(opened, wipe, at(2, 17)), Some(2));
        assert_eq!(day_of(opened, wipe, at(8, 16)), Some(7));
        // Avant l'ouverture et à partir du wipe : hors cycle.
        assert_eq!(day_of(opened, wipe, at(1, 16)), None);
        assert_eq!(day_of(opened, wipe, at(8, 17)), None);
        // Wipe repoussé à la main : on reste au jour 7 jusqu'au wipe.
        assert_eq!(day_of(opened, at(9, 17), at(9, 10)), Some(7));
    }

    #[test]
    fn money_held_at_the_wipe_becomes_jail_years() {
        // 1 an par tranche entière de 500 000 $, 40 ans au plus par serveur de jeu et par jour.
        let years: Vec<u32> = [0, 499_999, 500_000, 1_250_000, 20_000_000, 30_000_000].map(jail_years).to_vec();
        assert_eq!(years, [0, 0, 1, 2, 40, 40]);
        assert_eq!(jail_years(-5), 0);
    }

    #[test]
    fn a_stale_opening_rolls_forward_to_the_running_week() {
        // Un serveur de jeu rouvre à son wipe : une ouverture vieille de
        // plusieurs semaines désigne toujours la même heure, 7 jours plus tard.
        assert_eq!(running_week(at(1, 17), at(3, 9)), (at(1, 17), at(8, 17)));
        assert_eq!(running_week(at(1, 17), at(8, 17)), (at(8, 17), at(15, 17)));
        assert_eq!(running_week(at(1, 17), at(20, 0)), (at(15, 17), at(22, 17)));
        // Ouverture à venir : laissée telle quelle.
        assert_eq!(running_week(at(5, 17), at(3, 9)), (at(5, 17), at(12, 17)));
    }

    #[test]
    fn wipe_reminders_fall_a_day_and_an_hour_before() {
        let wipe = at(8, 17);
        let due = |now, day_sent, hour_sent| reminder_due(wipe, now, day_sent, hour_sent);
        // Plus de 24 h avant : rien.
        assert_eq!(due(at(7, 16), false, false), None);
        // De J-1 à H-1 : le rappel de la veille, une seule fois.
        assert_eq!(due(at(7, 17), false, false), Some(Reminder::Day));
        assert_eq!(due(at(8, 10), false, false), Some(Reminder::Day));
        assert_eq!(due(at(8, 10), true, false), None);
        // Dernière heure : le rappel de l'heure, même si celui de la veille a été manqué.
        assert_eq!(due(at(8, 16), false, false), Some(Reminder::Hour));
        assert_eq!(due(at(8, 16), true, false), Some(Reminder::Hour));
        assert_eq!(due(at(8, 16), true, true), None);
        // Wipe passé : plus rien à rappeler.
        assert_eq!(due(at(8, 17), false, false), None);
    }
}
