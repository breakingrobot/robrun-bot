//! Ops : événements planifiés du clan (conflits, braquages, raids, défenses),
//! avec réponses Présent, Retard, Absent, composition par trios, rappels,
//! vocal d'op et résultat à la clôture.
//!
//! Un conflit se joue en trois phases (enchères, pause, combat) dont les
//! horaires découlent de l'heure du combat, saisie à la création : les données
//! de la configuration du jeu (relevées par la communauté) donnent la durée des
//! enchères et de la pause.

pub mod actions;
pub mod calendar;
pub mod commands;
pub mod compose;
pub mod config;
pub mod cron;
pub mod interactions;
pub mod publish;
pub mod service;
pub mod views;

use crate::util::time::DbTime;
use jiff::{SignedDuration, ToSpan as _, civil::Date, tz::TimeZone};

/// Type d'op.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Commerce,
    District,
    Braquage,
    Raid,
    Defense,
}

impl Kind {
    pub const ALL: [Self; 5] = [Self::Commerce, Self::District, Self::Braquage, Self::Raid, Self::Defense];

    pub fn code(self) -> &'static str {
        match self {
            Self::Commerce => "commerce",
            Self::District => "district",
            Self::Braquage => "braquage",
            Self::Raid => "raid",
            Self::Defense => "defense",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.code() == code)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Commerce => "Conflit de commerce",
            Self::District => "Conflit de district",
            Self::Braquage => "Braquage",
            Self::Raid => "Raid",
            Self::Defense => "Défense",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Self::Commerce => "🏪",
            Self::District => "🗺️",
            Self::Braquage => "💰",
            Self::Raid => "💣",
            Self::Defense => "🛡️",
        }
    }

    /// Conflit : trois phases minutées, l'heure saisie est celle du combat.
    pub fn is_conflict(self) -> bool {
        matches!(self, Self::Commerce | Self::District)
    }

    /// Effectif imposé ou proposé : 3v3, 6v6 ou 12v12 pour un commerce (au
    /// choix, 3v3 par défaut), 12v12 pour un district, libre ailleurs.
    pub fn default_size(self) -> Option<u8> {
        match self {
            Self::Commerce => Some(3),
            Self::District => Some(12),
            _ => None,
        }
    }

    /// Effectifs acceptés ; `None` : tout effectif de 1 à `MAX_SIZE`.
    pub fn sizes(self) -> Option<&'static [u8]> {
        match self {
            Self::Commerce => Some(&[3, 6, 12]),
            Self::District => Some(&[12]),
            _ => None,
        }
    }
}

/// Effectif le plus grand accepté pour une op libre.
pub const MAX_SIZE: u8 = 30;

/// Vérifie l'effectif demandé pour un type d'op ; `None` : effectif par défaut.
pub fn check_size(kind: Kind, size: Option<i64>) -> Result<Option<u8>, String> {
    let Some(size) = size else { return Ok(kind.default_size()) };
    match kind.sizes() {
        Some(allowed) => u8::try_from(size).ok().filter(|size| allowed.contains(size)).map(Some).ok_or_else(|| {
            let list: Vec<String> = allowed.iter().map(|n| format!("{n}v{n}")).collect();
            format!("Effectif possible pour un {} : {}.", kind.label().to_lowercase(), list.join(", "))
        }),
        None => u8::try_from(size)
            .ok()
            .filter(|size| (1..=MAX_SIZE).contains(size))
            .map(Some)
            .ok_or_else(|| format!("L'effectif va de 1 à {MAX_SIZE} joueurs.")),
    }
}

/// Réponse d'un membre à une op.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(rename_all = "UPPERCASE")]
pub enum Status {
    Present,
    Retard,
    Absent,
}

impl Status {
    pub const ALL: [Self; 3] = [Self::Present, Self::Retard, Self::Absent];

    pub fn code(self) -> &'static str {
        match self {
            Self::Present => "PRESENT",
            Self::Retard => "RETARD",
            Self::Absent => "ABSENT",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.code().eq_ignore_ascii_case(code))
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Present => "Présent",
            Self::Retard => "Retard",
            Self::Absent => "Absent",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Self::Present => "✅",
            Self::Retard => "⏰",
            Self::Absent => "❌",
        }
    }

    /// Sera là, à l'heure ou en retard.
    pub fn coming(self) -> bool {
        matches!(self, Self::Present | Self::Retard)
    }
}

/// Issue d'une op close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Reussie,
    Echouee,
    Annulee,
}

impl Outcome {
    pub fn code(self) -> &'static str {
        match self {
            Self::Reussie => "REUSSIE",
            Self::Echouee => "ECHOUEE",
            Self::Annulee => "ANNULEE",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        [Self::Reussie, Self::Echouee, Self::Annulee].into_iter().find(|o| o.code().eq_ignore_ascii_case(code))
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Reussie => "Réussie",
            Self::Echouee => "Échouée",
            Self::Annulee => "Annulée",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Self::Reussie => "🏆",
            Self::Echouee => "💀",
            Self::Annulee => "🚫",
        }
    }
}

/// Phase d'un conflit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaseKind {
    Encheres,
    Pause,
    Combat,
}

impl PhaseKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Encheres => "encheres",
            Self::Pause => "pause",
            Self::Combat => "combat",
        }
    }

    /// Libellé de la phase : les enchères d'un district sont des revendications.
    pub fn label(self, kind: Kind) -> &'static str {
        match self {
            Self::Encheres if kind == Kind::District => "Revendications",
            Self::Encheres => "Enchères",
            Self::Pause => "Pause",
            Self::Combat => "Combat",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Phase {
    pub kind: PhaseKind,
    pub starts: DbTime,
    pub ends: DbTime,
}

/// Durée d'un combat de conflit.
const COMBAT_MINUTES: i64 = 30;
/// Commerce : les enchères ouvrent 3 h 30 avant le combat et ferment 1 h avant.
const COMMERCE_AUCTION_LEAD: (i64, i64) = (210, 60);
/// District : revendications de 07 h à 16 h UTC le jour du combat.
const DISTRICT_CLAIMS_UTC: (i8, i8) = (7, 16);
/// Combats de commerce (UTC) : 3 h 30 après chacune des six ouvertures d'enchères.
const COMMERCE_COMBATS_UTC: [(i8, i8); 6] = [(0, 30), (4, 30), (8, 30), (12, 30), (16, 30), (20, 30)];
/// Combat de district par défaut (UTC).
const DISTRICT_COMBAT_UTC: (i8, i8) = (18, 0);

fn minutes(n: i64) -> SignedDuration {
    SignedDuration::from_mins(n)
}

/// Jour UTC d'un instant.
fn utc_day(at: DbTime) -> Date {
    TimeZone::UTC.to_datetime(at.0).date()
}

/// Instant `HH:MM` UTC du jour `day`.
fn utc_at(day: Date, hour: i8, minute: i8) -> DbTime {
    DbTime(TimeZone::UTC.to_timestamp(day.at(hour, minute, 0, 0)).expect("heure UTC valide"))
}

/// Phases d'un conflit dont le combat commence à `combat` ; vide pour une op
/// qui n'est pas un conflit.
pub fn phases(kind: Kind, combat: DbTime) -> Vec<Phase> {
    let auction = match kind {
        Kind::Commerce => {
            let (open, close) = COMMERCE_AUCTION_LEAD;
            (DbTime(combat.0 - minutes(open)), DbTime(combat.0 - minutes(close)))
        }
        Kind::District => {
            let day = utc_day(combat);
            let at = |hour| utc_at(day, hour, 0);
            let (open, close) = (at(DISTRICT_CLAIMS_UTC.0), at(DISTRICT_CLAIMS_UTC.1));
            // Combat avancé avant la fin des revendications : elles s'arrêtent au combat.
            (open.min(combat), close.min(combat))
        }
        _ => return Vec::new(),
    };
    let mut phases = vec![Phase { kind: PhaseKind::Encheres, starts: auction.0, ends: auction.1 }];
    if auction.1 < combat {
        phases.push(Phase { kind: PhaseKind::Pause, starts: auction.1, ends: combat });
    }
    phases.push(Phase { kind: PhaseKind::Combat, starts: combat, ends: DbTime(combat.0 + minutes(COMBAT_MINUTES)) });
    phases
}

/// Phase en cours à `now`.
pub fn current_phase(phases: &[Phase], now: DbTime) -> Option<Phase> {
    phases.iter().copied().find(|phase| phase.starts <= now && now < phase.ends)
}

/// Heure de combat proposée dans le formulaire : le prochain combat de commerce
/// (ou de district) après `now`.
pub fn next_combat(kind: Kind, now: DbTime) -> DbTime {
    let slots: &[(i8, i8)] = match kind {
        Kind::District => &[DISTRICT_COMBAT_UTC],
        _ => &COMMERCE_COMBATS_UTC,
    };
    let today = utc_day(now);
    (0..=1)
        .flat_map(|offset: i64| {
            let day = today + offset.days();
            slots.iter().map(move |&(h, m)| utc_at(day, h, m))
        })
        .find(|slot| *slot > now)
        .expect("un créneau existe dans les 24 h")
}

/// Sort de la publication d'une op toute neuve sur Discord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Publication {
    /// Publiée dans le salon des ops.
    Done,
    /// Aucun salon des ops n'est réglé : visible sur le site seulement.
    NoChannel,
    /// Un salon est réglé mais Discord a refusé (droits, salon supprimé…).
    Failed,
}

/// Rappel avant une op (avant le combat pour un conflit).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reminder {
    Hour,
    Quarter,
}

impl Reminder {
    pub fn lead(self) -> SignedDuration {
        match self {
            Self::Hour => SignedDuration::from_hours(1),
            Self::Quarter => SignedDuration::from_mins(15),
        }
    }
}

/// Rappel à envoyer à `now` pour une op qui commence à `starts`. Un rappel
/// manqué (bot arrêté) n'est pas rattrapé une fois le suivant atteint.
pub fn reminder_due(starts: DbTime, now: DbTime, hour_sent: bool, quarter_sent: bool) -> Option<Reminder> {
    let left = starts.0 - now.0;
    if left <= SignedDuration::ZERO {
        None
    } else if left <= Reminder::Quarter.lead() {
        (!quarter_sent).then_some(Reminder::Quarter)
    } else if left <= Reminder::Hour.lead() {
        (!hour_sent).then_some(Reminder::Hour)
    } else {
        None
    }
}

/// Le vocal d'op s'ouvre 30 minutes avant le début.
pub const VOICE_LEAD_MINUTES: i64 = 30;
/// Sans clôture, le vocal d'op disparaît 6 heures après le début.
pub const VOICE_MAX_HOURS: i64 = 6;

/// Que faire du vocal d'une op ouverte à `now`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceStep {
    Open,
    Remove,
    Keep,
}

pub fn voice_step(starts: DbTime, now: DbTime, has_voice: bool, already_opened: bool) -> VoiceStep {
    let expired = now.0 >= starts.0 + SignedDuration::from_hours(VOICE_MAX_HOURS);
    if expired {
        return if has_voice { VoiceStep::Remove } else { VoiceStep::Keep };
    }
    let due = now.0 >= starts.0 - minutes(VOICE_LEAD_MINUTES);
    if due && !has_voice && !already_opened { VoiceStep::Open } else { VoiceStep::Keep }
}

/// Une suppression du vocal qui échoue (droits retirés, Discord indisponible)
/// est retentée jusqu'à une heure après son échéance (clôture, ou 6 h après le
/// début), puis abandonnée : le salon reste, la tâche ne boucle pas.
pub fn voice_removal_given_up(starts: DbTime, closed_at: Option<DbTime>, now: DbTime) -> bool {
    let deadline = closed_at.map_or(starts.0 + SignedDuration::from_hours(VOICE_MAX_HOURS), |closed| closed.0);
    now.0 >= deadline + SignedDuration::from_hours(1)
}

/// Ce que la tâche de fond doit faire pour une op, à cet instant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Remind(Reminder),
    Phase(PhaseKind),
    OpenVoice,
    RemoveVoice,
}

/// Étapes dues pour `op` à `now`, dans l'ordre où les faire.
pub fn plan(op: &service::Op, now: DbTime) -> Vec<Step> {
    // Op close : seul reste à supprimer un vocal dont la suppression a échoué.
    if !op.is_open() {
        return if op.voice_channel_id.is_some() { vec![Step::RemoveVoice] } else { Vec::new() };
    }
    let mut steps = Vec::new();
    match voice_step(op.starts_at, now, op.voice_channel_id.is_some(), op.voice_opened_at.is_some()) {
        VoiceStep::Open => steps.push(Step::OpenVoice),
        VoiceStep::Remove => steps.push(Step::RemoveVoice),
        VoiceStep::Keep => {}
    }
    if let Some(reminder) =
        reminder_due(op.starts_at, now, op.reminded_hour_at.is_some(), op.reminded_quarter_at.is_some())
    {
        steps.push(Step::Remind(reminder));
    }
    if let Some(phase) = current_phase(&phases(op.kind(), op.starts_at), now)
        && op.phase_notified.as_deref() != Some(phase.kind.code())
    {
        steps.push(Step::Phase(phase.kind));
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(day: i8, hour: i8, minute: i8) -> DbTime {
        crate::util::time::utc(2026, 12, day, hour, minute, 0)
    }

    #[test]
    fn kinds_and_statuses_round_trip_their_codes() {
        for kind in Kind::ALL {
            assert_eq!(Kind::from_code(kind.code()), Some(kind));
        }
        for status in Status::ALL {
            assert_eq!(Status::from_code(status.code()), Some(status));
        }
        assert_eq!(Status::from_code("retard"), Some(Status::Retard));
        assert!(Status::Retard.coming() && !Status::Absent.coming());
        assert_eq!(Outcome::from_code("reussie"), Some(Outcome::Reussie));
    }

    #[test]
    fn sizes_follow_the_kind_of_op() {
        assert_eq!(check_size(Kind::Commerce, None), Ok(Some(3)));
        assert_eq!(check_size(Kind::Commerce, Some(6)), Ok(Some(6)));
        assert_eq!(
            check_size(Kind::Commerce, Some(5)).unwrap_err(),
            "Effectif possible pour un conflit de commerce : 3v3, 6v6, 12v12."
        );
        assert_eq!(check_size(Kind::District, None), Ok(Some(12)));
        assert!(check_size(Kind::District, Some(6)).is_err());
        assert_eq!(check_size(Kind::Raid, None), Ok(None));
        assert_eq!(check_size(Kind::Raid, Some(9)), Ok(Some(9)));
        assert!(check_size(Kind::Raid, Some(0)).is_err() && check_size(Kind::Raid, Some(31)).is_err());
    }

    #[test]
    fn a_trade_conflict_auctions_then_pauses_an_hour_before_combat() {
        let combat = utc(5, 16, 30);
        let phases = phases(Kind::Commerce, combat);
        let spans: Vec<_> = phases.iter().map(|p| (p.kind, p.starts, p.ends)).collect();
        assert_eq!(
            spans,
            [
                (PhaseKind::Encheres, utc(5, 13, 0), utc(5, 15, 30)),
                (PhaseKind::Pause, utc(5, 15, 30), utc(5, 16, 30)),
                (PhaseKind::Combat, utc(5, 16, 30), utc(5, 17, 0)),
            ]
        );
        assert_eq!(current_phase(&phases, utc(5, 16, 0)).map(|p| p.kind), Some(PhaseKind::Pause));
        assert_eq!(current_phase(&phases, utc(5, 17, 0)), None);
        assert!(super::phases(Kind::Raid, combat).is_empty());
    }

    #[test]
    fn district_claims_run_from_seven_to_four_utc_and_stop_at_an_early_combat() {
        let phases = phases(Kind::District, utc(5, 18, 0));
        assert_eq!((phases[0].starts, phases[0].ends), (utc(5, 7, 0), utc(5, 16, 0)));
        assert_eq!((phases[1].kind, phases[1].ends), (PhaseKind::Pause, utc(5, 18, 0)));
        // Combat à 15 h : pas de pause.
        let early = super::phases(Kind::District, utc(5, 15, 0));
        let kinds: Vec<_> = early.iter().map(|p| p.kind).collect();
        assert_eq!(kinds, [PhaseKind::Encheres, PhaseKind::Combat]);
        assert_eq!(early[0].ends, utc(5, 15, 0));
    }

    #[test]
    fn the_form_suggests_the_next_combat() {
        assert_eq!(next_combat(Kind::Commerce, utc(5, 10, 0)), utc(5, 12, 30));
        assert_eq!(next_combat(Kind::Commerce, utc(5, 12, 30)), utc(5, 16, 30));
        assert_eq!(next_combat(Kind::Commerce, utc(5, 22, 0)), utc(6, 0, 30));
        assert_eq!(next_combat(Kind::District, utc(5, 19, 0)), utc(6, 18, 0));
        assert_eq!(next_combat(Kind::Raid, utc(5, 10, 0)), utc(5, 12, 30));
    }

    #[test]
    fn reminders_go_out_an_hour_then_a_quarter_before() {
        let starts = utc(5, 21, 0);
        assert_eq!(reminder_due(starts, utc(5, 19, 30), false, false), None);
        assert_eq!(reminder_due(starts, utc(5, 20, 0), false, false), Some(Reminder::Hour));
        assert_eq!(reminder_due(starts, utc(5, 20, 10), true, false), None);
        assert_eq!(reminder_due(starts, utc(5, 20, 45), true, false), Some(Reminder::Quarter));
        // Op créée 10 minutes avant : seul le rappel du quart d'heure part.
        assert_eq!(reminder_due(starts, utc(5, 20, 50), false, false), Some(Reminder::Quarter));
        assert_eq!(reminder_due(starts, utc(5, 21, 0), false, false), None);
    }

    #[test]
    fn the_background_task_plans_each_step_once() {
        let mut op = service::Op::sample("op1", Kind::Commerce, "Port", Some(3), utc(5, 16, 30));
        assert_eq!(plan(&op, utc(5, 12, 0)), []);
        assert_eq!(plan(&op, utc(5, 13, 0)), [Step::Phase(PhaseKind::Encheres)]);
        op.phase_notified = Some("encheres".to_owned());
        assert_eq!(plan(&op, utc(5, 15, 30)), [Step::Remind(Reminder::Hour), Step::Phase(PhaseKind::Pause)]);
        op.reminded_hour_at = Some(utc(5, 15, 30));
        op.phase_notified = Some("pause".to_owned());
        assert_eq!(plan(&op, utc(5, 16, 0)), [Step::OpenVoice]);
        op.voice_channel_id = Some("555".to_owned());
        op.voice_opened_at = Some(utc(5, 16, 0));
        assert_eq!(plan(&op, utc(5, 16, 15)), [Step::Remind(Reminder::Quarter)]);
        op.reminded_quarter_at = Some(utc(5, 16, 15));
        assert_eq!(plan(&op, utc(5, 16, 30)), [Step::Phase(PhaseKind::Combat)]);
        op.phase_notified = Some("combat".to_owned());
        assert_eq!(plan(&op, utc(5, 18, 0)), []);
        assert_eq!(plan(&op, utc(5, 22, 30)), [Step::RemoveVoice]);
    }

    #[test]
    fn a_closed_op_whose_voice_could_not_be_dropped_only_retries_the_removal() {
        let mut op = service::Op::sample("op1", Kind::Raid, "Raid", None, utc(5, 21, 0));
        op.voice_channel_id = Some("555".to_owned());
        op.voice_opened_at = Some(utc(5, 20, 30));
        op.close_for_test(Outcome::Reussie, None);
        assert_eq!(plan(&op, utc(5, 21, 0)), [Step::RemoveVoice], "ni rappel ni phase après la clôture");
        op.voice_channel_id = None;
        assert_eq!(plan(&op, utc(5, 21, 0)), []);
    }

    #[test]
    fn a_failing_voice_removal_is_given_up_an_hour_after_its_deadline() {
        let starts = utc(5, 21, 0);
        // Sans clôture : échéance 6 h après le début, abandon une heure plus tard.
        assert!(!voice_removal_given_up(starts, None, utc(6, 3, 59)));
        assert!(voice_removal_given_up(starts, None, utc(6, 4, 0)));
        // Close : une heure après la clôture.
        assert!(!voice_removal_given_up(starts, Some(utc(5, 22, 0)), utc(5, 22, 59)));
        assert!(voice_removal_given_up(starts, Some(utc(5, 22, 0)), utc(5, 23, 0)));
    }

    #[test]
    fn the_op_voice_opens_half_an_hour_before_and_goes_after_six_hours() {
        let starts = utc(5, 21, 0);
        assert_eq!(voice_step(starts, utc(5, 20, 29), false, false), VoiceStep::Keep);
        assert_eq!(voice_step(starts, utc(5, 20, 30), false, false), VoiceStep::Open);
        assert_eq!(voice_step(starts, utc(5, 22, 0), true, true), VoiceStep::Keep);
        // Supprimé à la main : pas recréé.
        assert_eq!(voice_step(starts, utc(5, 22, 0), false, true), VoiceStep::Keep);
        assert_eq!(voice_step(starts, utc(6, 3, 0), true, true), VoiceStep::Remove);
        assert_eq!(voice_step(starts, utc(6, 3, 0), false, false), VoiceStep::Keep);
    }
}
