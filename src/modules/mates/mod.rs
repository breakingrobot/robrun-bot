//! Recherche de mates : un membre lance une recherche pour une activité
//! prédéfinie, d'autres rejoignent ; quand le groupe est complet, un vocal
//! temporaire s'ouvre (mécanisme unique des vocaux, `modules::vocaux`). Chacun
//! s'abonne aux activités qui l'intéressent ; les joueurs en jeu sans équipe
//! connectée sont suggérés (d'après « Qui est en jeu »).
//!
//! Ce fichier tient les règles pures ; la base, Discord et le site sont dans
//! les sous-modules.

pub mod actions;
pub mod commands;
pub mod config;
pub mod cron;
pub mod interactions;
pub mod publish;
pub mod service;
pub mod views;

use crate::util::time::DbTime;
use jiff::SignedDuration;
use std::collections::{HashMap, HashSet};

/// Taille d'un groupe : le jeu plafonne un groupe à 3 joueurs.
pub const GROUP_MIN: i64 = 2;
pub const GROUP_MAX: i64 = 3;
/// Précision libre de la recherche (« banque », « ramenez des perceuses »…).
pub const NOTE_MAX: usize = 100;
/// Une recherche qui ne se remplit pas est close d'office au bout de ce délai.
pub const OPEN_MINUTES: i64 = 60;
/// Un groupe formé quitte le tableau au bout de ce délai.
pub const FORMED_HOURS: i64 = 3;
/// Anti-abus : recherches lancées par une même personne sur une heure glissante
/// (chacune appelle les abonnés de son activité).
pub const LAUNCHES_PER_HOUR: usize = 3;
/// Début du refus de l'anti-abus.
pub const LAUNCH_LIMITED: &str = "Tu as lancé";

/// Activité prédéfinie : code stable (base, API, `custom_id`), libellé, taille par défaut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Activity {
    pub code: &'static str,
    pub label: &'static str,
    pub emoji: &'static str,
    pub size: i64,
}

/// Activités proposées. Pour en ajouter une : une ligne ici (le code ne doit
/// plus changer ensuite, il est enregistré avec les recherches et les abonnements).
pub const ACTIVITIES: &[Activity] = &[
    Activity { code: "braquage", label: "Braquage", emoji: "💰", size: 3 },
    Activity { code: "ville", label: "Virée en ville et revente", emoji: "🏙️", size: 3 },
    Activity { code: "raid", label: "Raid de base", emoji: "🧨", size: 3 },
    Activity { code: "cargo", label: "Ouverture de cargo", emoji: "📦", size: 3 },
    Activity { code: "production", label: "Culture et labo", emoji: "🌿", size: 2 },
    Activity { code: "libre", label: "Jouer ensemble", emoji: "🎮", size: 3 },
];

impl Activity {
    pub fn find(code: &str) -> Option<&'static Self> {
        let code = code.trim();
        ACTIVITIES.iter().find(|activity| activity.code.eq_ignore_ascii_case(code))
    }

    /// « 💰 Braquage ».
    pub fn title(&self) -> String {
        format!("{} {}", self.emoji, self.label)
    }

    /// Libellé d'un code enregistré ; une activité retirée depuis garde son code.
    pub fn title_of(code: &str) -> String {
        Self::find(code).map_or_else(|| code.to_owned(), Self::title)
    }
}

/// Recherche à lancer, vérifiée.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewSearch {
    pub activity: &'static Activity,
    pub size: i64,
    pub note: Option<String>,
}

/// Vérifie une recherche saisie. Sans taille : celle de l'activité.
pub fn parse_search(activity: &str, size: Option<i64>, note: Option<&str>) -> Result<NewSearch, String> {
    let Some(activity) = Activity::find(activity) else {
        let known: Vec<&str> = ACTIVITIES.iter().map(|a| a.label).collect();
        return Err(format!("Activité inconnue : choisis parmi {}.", known.join(", ")));
    };
    let size = size.unwrap_or(activity.size);
    if !(GROUP_MIN..=GROUP_MAX).contains(&size) {
        return Err(format!("Un groupe compte {GROUP_MIN} ou {GROUP_MAX} joueurs."));
    }
    let note = note.map(str::trim).filter(|n| !n.is_empty());
    if note.is_some_and(|n| n.chars().count() > NOTE_MAX) {
        return Err(format!("La précision tient en {NOTE_MAX} caractères."));
    }
    Ok(NewSearch { activity, size, note: note.map(str::to_owned) })
}

/// Anti-abus : `launched` = recherches lancées par la personne depuis une heure.
pub fn may_launch(launched: &[DbTime], now: DbTime) -> Result<(), String> {
    let hour_ago = now.0 - SignedDuration::from_hours(1);
    let mut recent: Vec<&DbTime> = launched.iter().filter(|at| at.0 > hour_ago).collect();
    if recent.len() < LAUNCHES_PER_HOUR {
        return Ok(());
    }
    recent.sort();
    let free = recent.first().map_or(now.0, |oldest| oldest.0 + SignedDuration::from_hours(1));
    Err(format!(
        "{LAUNCH_LIMITED} {} recherches en une heure : nouvelle recherche possible <t:{}:R>. Rejoins plutôt un groupe en \
         cours.",
        recent.len(),
        free.as_second()
    ))
}

/// Places d'une recherche, vues au moment d'agir.
#[derive(Clone, Copy, Debug)]
pub struct Slot<'a> {
    pub size: i64,
    /// Lanceur compris, dans l'ordre d'arrivée.
    pub members: &'a [String],
    /// Lanceur (il a pu quitter le serveur depuis).
    pub host: &'a str,
    /// Places à prendre : ni close, ni expirée, ni déjà formée.
    pub open: bool,
}

impl Slot<'_> {
    pub fn is_full(&self) -> bool {
        i64::try_from(self.members.len()).unwrap_or(i64::MAX) >= self.size
    }

    pub fn has(&self, user: &str) -> bool {
        self.members.iter().any(|member| member == user)
    }
}

/// Peut rejoindre ? `busy` : la personne est déjà dans une autre recherche
/// ouverte (une seule à la fois). `Ok(true)` : elle complète le groupe.
pub fn may_join(slot: &Slot<'_>, user: &str, busy: bool) -> Result<bool, String> {
    if !slot.open {
        return Err("Cette recherche n'est plus ouverte : close, ou groupe déjà formé.".to_owned());
    }
    if slot.has(user) {
        return Err("Tu es déjà dans ce groupe.".to_owned());
    }
    if slot.is_full() {
        return Err("Ce groupe est déjà complet.".to_owned());
    }
    if busy {
        return Err("Tu es déjà dans une autre recherche : quitte-la d'abord (`/mates quitter`).".to_owned());
    }
    Ok(i64::try_from(slot.members.len() + 1).unwrap_or(i64::MAX) >= slot.size)
}

/// Peut quitter ? Seulement une recherche encore ouverte ; le lanceur la clôt.
pub fn may_leave(slot: &Slot<'_>, user: &str) -> Result<(), String> {
    if !slot.has(user) {
        return Err("Tu n'es pas dans ce groupe.".to_owned());
    }
    if !slot.open || slot.is_full() {
        return Err("Le groupe est formé : quitte simplement le vocal.".to_owned());
    }
    if slot.host == user {
        return Err("Tu as lancé cette recherche : « Clore » l'annule.".to_owned());
    }
    Ok(())
}

/// Peut clore : le lanceur, ou le staff (`mates.gerer`).
pub fn may_close(user: &str, host: &str, manager: bool) -> bool {
    manager || user == host
}

/// Fin d'une recherche qui ne se remplit pas.
pub fn expires_at(created_at: DbTime) -> DbTime {
    DbTime(created_at.0 + SignedDuration::from_mins(OPEN_MINUTES))
}

/// Étape de la tâche de fond pour une recherche.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Personne n'est venu à temps : close d'office.
    Expire,
    /// Groupe formé depuis longtemps : il quitte le tableau.
    Archive,
}

/// État d'une recherche vu par la tâche de fond.
#[derive(Clone, Copy, Debug)]
pub struct Watch {
    pub created_at: DbTime,
    pub filled_at: Option<DbTime>,
    pub closed: bool,
}

/// Étape due à `now`.
pub fn plan(watch: &Watch, now: DbTime) -> Option<Step> {
    if watch.closed {
        return None;
    }
    match watch.filled_at {
        Some(filled) => (now.0 >= filled.0 + SignedDuration::from_hours(FORMED_HOURS)).then_some(Step::Archive),
        None => (now.0 >= expires_at(watch.created_at).0).then_some(Step::Expire),
    }
}

/// Joueurs en jeu sans équipe connectée : aucun de leurs coéquipiers (de
/// n'importe laquelle de leurs équipes du cycle) n'est en jeu, ou pas
/// d'équipe du tout. `excluded` : la personne qui regarde, qui est déjà dans
/// une recherche ouverte.
pub fn lonely_players(
    in_game: &[String],
    teammates: &HashMap<String, Vec<String>>,
    excluded: &HashSet<String>,
) -> Vec<String> {
    let playing: HashSet<&str> = in_game.iter().map(String::as_str).collect();
    let mut lonely: Vec<String> = in_game
        .iter()
        .filter(|user| !excluded.contains(*user))
        .filter(|user| {
            teammates.get(*user).is_none_or(|mates| mates.iter().all(|mate| !playing.contains(mate.as_str())))
        })
        .cloned()
        .collect();
    lonely.sort();
    lonely.dedup();
    lonely
}

/// Membres d'un groupe formé à déplacer dans son vocal : ceux déjà en vocal.
/// Sans eux, pas de vocal : vide, les vocaux temporaires le supprimeraient
/// avant l'arrivée du groupe.
pub fn to_move(members: &[String], in_voice: &HashSet<String>) -> Vec<String> {
    members.iter().filter(|user| in_voice.contains(*user)).cloned().collect()
}

/// Abonnés à prévenir d'une recherche : sauf qui y est déjà (le lanceur compris).
pub fn to_call(subscribers: &[String], members: &[String]) -> Vec<String> {
    let mut called: Vec<String> = subscribers.iter().filter(|user| !members.contains(user)).cloned().collect();
    called.sort();
    called.dedup();
    called
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hour: i8, minute: i8) -> DbTime {
        crate::util::time::utc(2026, 12, 5, hour, minute, 0)
    }

    fn users(list: &[&str]) -> Vec<String> {
        list.iter().map(|u| (*u).to_owned()).collect()
    }

    #[test]
    fn activities_are_predefined_with_a_group_size_the_game_allows() {
        assert!(!ACTIVITIES.is_empty());
        for activity in ACTIVITIES {
            assert!((GROUP_MIN..=GROUP_MAX).contains(&activity.size), "{}", activity.code);
            assert_eq!(Activity::find(activity.code).map(|a| a.label), Some(activity.label));
        }
        assert_eq!(Activity::find(" BRAQUAGE ").map(|a| a.code), Some("braquage"));
        assert!(Activity::find("poker").is_none());
        let codes: HashSet<&str> = ACTIVITIES.iter().map(|a| a.code).collect();
        assert_eq!(codes.len(), ACTIVITIES.len(), "codes uniques");
    }

    #[test]
    fn a_search_takes_an_activity_a_size_and_an_optional_note() {
        let search = parse_search("braquage", None, Some("  banque, ramenez des perceuses ")).unwrap();
        assert_eq!((search.activity.code, search.size), ("braquage", 3));
        assert_eq!(search.note.as_deref(), Some("banque, ramenez des perceuses"));
        assert_eq!(parse_search("braquage", Some(2), Some("   ")).unwrap().note, None);
        assert!(parse_search("poker", None, None).unwrap_err().contains("Activité inconnue"));
        assert_eq!(parse_search("braquage", Some(4), None).unwrap_err(), "Un groupe compte 2 ou 3 joueurs.");
        assert!(parse_search("braquage", Some(1), None).is_err());
        assert!(parse_search("braquage", None, Some(&"x".repeat(NOTE_MAX + 1))).is_err());
    }

    fn slot<'a>(size: i64, members: &'a [String]) -> Slot<'a> {
        Slot { size, members, host: "host", open: true }
    }

    #[test]
    fn joining_fills_the_group_until_it_is_complete() {
        let two = users(&["host", "u2"]);
        assert_eq!(may_join(&slot(3, &two), "u3", false), Ok(true), "le troisième complète le trio");
        assert_eq!(may_join(&slot(3, &users(&["host"])), "u2", false), Ok(false));
        assert!(may_join(&slot(3, &two), "u2", false).unwrap_err().contains("déjà"));
        let full = users(&["host", "u2", "u3"]);
        assert!(may_join(&slot(3, &full), "u4", false).unwrap_err().contains("complet"));
        let closed = Slot { open: false, ..slot(3, &two) };
        assert!(may_join(&closed, "u4", false).unwrap_err().contains("plus ouverte"));
        assert!(may_join(&slot(3, &two), "u4", true).unwrap_err().contains("autre recherche"));
    }

    #[test]
    fn leaving_is_for_a_search_still_open_and_the_host_cancels_instead() {
        let two = users(&["host", "u2"]);
        assert_eq!(may_leave(&slot(3, &two), "u2"), Ok(()));
        assert!(may_leave(&slot(3, &two), "u9").unwrap_err().contains("pas dans"));
        assert!(may_leave(&slot(3, &two), "host").unwrap_err().contains("Clore"));
        let full = users(&["host", "u2", "u3"]);
        assert!(may_leave(&slot(3, &full), "u2").unwrap_err().contains("formé"));
        // Le lanceur parti du serveur : le premier membre restant n'est pas le lanceur.
        let orphan = users(&["u2", "u3"]);
        assert_eq!(may_leave(&slot(3, &orphan), "u2"), Ok(()));
        // Groupe formé puis amputé d'un départ : il reste formé.
        let formed = Slot { open: false, ..slot(3, &two) };
        assert!(may_leave(&formed, "u2").unwrap_err().contains("formé"));
    }

    #[test]
    fn the_host_or_the_staff_closes_a_search() {
        assert!(may_close("host", "host", false));
        assert!(may_close("lina", "host", true));
        assert!(!may_close("u2", "host", false));
    }

    #[test]
    fn a_search_expires_after_an_hour_and_a_formed_group_after_three() {
        let open = Watch { created_at: at(20, 0), filled_at: None, closed: false };
        assert_eq!(plan(&open, at(20, 59)), None);
        assert_eq!(plan(&open, at(21, 0)), Some(Step::Expire));
        let formed = Watch { filled_at: Some(at(20, 30)), ..open };
        assert_eq!(plan(&formed, at(23, 29)), None);
        assert_eq!(plan(&formed, at(23, 30)), Some(Step::Archive));
        assert_eq!(plan(&Watch { closed: true, ..open }, at(23, 59)), None);
        assert_eq!(expires_at(at(20, 0)), at(21, 0));
    }

    #[test]
    fn players_in_game_without_a_connected_teammate_are_suggested() {
        let in_game = users(&["solo", "alpha1", "alpha2", "bravo1", "busy", "me"]);
        // Alpha joue à deux ; Bravo n'a que bravo1 en jeu ; solo n'a pas d'équipe.
        let teammates: HashMap<String, Vec<String>> = [
            ("alpha1", vec!["alpha2", "alpha3"]),
            ("alpha2", vec!["alpha1", "alpha3"]),
            ("bravo1", vec!["bravo2", "bravo3"]),
        ]
        .into_iter()
        .map(|(user, mates)| (user.to_owned(), users(&mates)))
        .collect();
        let excluded: HashSet<String> = ["busy", "me"].map(str::to_owned).into();
        assert_eq!(lonely_players(&in_game, &teammates, &excluded), ["bravo1", "solo"]);
        assert!(lonely_players(&[], &teammates, &excluded).is_empty());
    }

    #[test]
    fn a_person_launches_three_searches_an_hour_at_most() {
        let now = at(20, 0);
        assert_eq!(may_launch(&[at(19, 10), at(19, 40)], now), Ok(()));
        let refused = may_launch(&[at(19, 40), at(19, 10), at(19, 50)], now).unwrap_err();
        // La plus ancienne sort de l'heure à 20 h 10.
        assert!(refused.contains(&format!("<t:{}:R>", at(20, 10).unix())), "{refused}");
        assert!(refused.starts_with(LAUNCH_LIMITED));
        assert_eq!(may_launch(&[at(18, 59), at(19, 10), at(19, 40)], now), Ok(()), "plus d'une heure");
    }

    #[test]
    fn the_group_voice_opens_only_for_members_already_in_voice() {
        let members = users(&["host", "u2", "u3"]);
        let in_voice: HashSet<String> = ["u3", "u9", "host"].map(str::to_owned).into();
        assert_eq!(to_move(&members, &in_voice), ["host", "u3"]);
        // Personne en vocal : pas de vocal, il serait supprimé vide avant l'arrivée du groupe.
        assert!(to_move(&members, &HashSet::new()).is_empty());
    }

    #[test]
    fn subscribers_are_called_except_the_host_and_those_already_in() {
        let subscribers = users(&["u1", "host", "u2", "u3", "u1"]);
        assert_eq!(to_call(&subscribers, &users(&["host", "u2"])), ["u1", "u3"]);
    }
}
