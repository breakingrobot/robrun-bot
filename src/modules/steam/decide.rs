//! Décisions de la relève Steam, sans réseau ni base : quels messages privés
//! partent, à partir de l'état observé et de l'heure.

use super::State;
use crate::modules::equipes::service::Team;
use crate::util::time::DbTime;
use std::collections::{HashMap, HashSet};

/// Ce qu'il faut faire de l'avis « profil privé » d'un membre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrivateNotice {
    /// Envoyer la marche à suivre et s'en souvenir.
    Send,
    /// Le profil est redevenu public : oublier l'avis envoyé.
    Clear,
    Nothing,
}

/// Avis « profil privé » : une fois par passage en privé, jamais à chaque relève.
pub fn private_notice(state: &State, notified: bool) -> PrivateNotice {
    match (state, notified) {
        (State::Private, false) => PrivateNotice::Send,
        (State::Private, true) => PrivateNotice::Nothing,
        (_, true) => PrivateNotice::Clear,
        (_, false) => PrivateNotice::Nothing,
    }
}

/// Délai de chaque relance d'accueil après le premier envoi (J+1, J+3).
const WELCOME_RELAUNCHES: [i64; 2] = [1, 3];

/// Relance d'accueil due, `sent_count` messages déjà partis depuis `first_sent`.
pub fn welcome_due(sent_count: i64, first_sent: DbTime, now: DbTime) -> bool {
    let Some(days) = usize::try_from(sent_count - 1).ok().and_then(|index| WELCOME_RELAUNCHES.get(index)) else {
        return false;
    };
    now.0 - first_sent.0 >= chrono::Duration::days(*days)
}

/// Délai sans second message pour le même coéquipier : une déconnexion brève
/// ouvre une nouvelle session de jeu, elle ne mérite pas un nouveau message.
pub const WATCH_COOLDOWN: chrono::Duration = chrono::Duration::hours(1);

/// Messages « ton coéquipier est en jeu » à envoyer : (abonné, coéquipier).
///
/// `started` : membres dont une session de jeu vient de commencer ; `playing` :
/// membres en jeu (un abonné qui joue déjà n'est pas dérangé) ; `last` : dernier
/// message envoyé par (abonné, coéquipier).
pub fn watch_alerts(
    started: &[String],
    teams: &[Team],
    watchers: &HashSet<String>,
    playing: &HashSet<String>,
    last: &HashMap<(String, String), DbTime>,
    now: DbTime,
) -> Vec<(String, String)> {
    let mut alerts = Vec::new();
    for player in started {
        for team in teams.iter().filter(|team| team.members.iter().any(|m| &m.user_id == player)) {
            for member in &team.members {
                let watcher = &member.user_id;
                let pair = (watcher.clone(), player.clone());
                let recent = last.get(&pair).is_some_and(|sent| now.0 - sent.0 < WATCH_COOLDOWN);
                if watcher != player
                    && watchers.contains(watcher)
                    && !playing.contains(watcher)
                    && !recent
                    && !alerts.contains(&pair)
                {
                    alerts.push(pair);
                }
            }
        }
    }
    alerts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::equipes::service::{Member, Role};
    use chrono::TimeZone as _;

    fn at(day: u32, hour: u32) -> DbTime {
        DbTime(chrono::Utc.with_ymd_and_hms(2026, 12, day, hour, 0, 0).unwrap())
    }

    #[test]
    fn a_private_profile_is_reported_once() {
        assert_eq!(private_notice(&State::Private, false), PrivateNotice::Send);
        // Déjà signalé : pas de nouveau message à chaque minute.
        assert_eq!(private_notice(&State::Private, true), PrivateNotice::Nothing);
        // Redevenu public : la marque s'efface, un prochain passage en privé sera signalé.
        assert_eq!(private_notice(&State::InGame, true), PrivateNotice::Clear);
        assert_eq!(private_notice(&State::Offline, false), PrivateNotice::Nothing);
    }

    #[test]
    fn the_welcome_is_sent_again_on_day_one_and_day_three() {
        let first = at(1, 20);
        // Premier envoi fait : relance à J+1, pas avant.
        assert!(!welcome_due(1, first, at(2, 19)));
        assert!(welcome_due(1, first, at(2, 20)));
        // Seconde relance à J+3.
        assert!(!welcome_due(2, first, at(3, 21)));
        assert!(welcome_due(2, first, at(4, 20)));
        // Deux relances au plus.
        assert!(!welcome_due(3, first, at(20, 0)));
    }

    fn team(name: &str, members: &[&str]) -> Team {
        Team {
            id: name.to_owned(),
            cycle_id: "c1".into(),
            name: name.to_owned(),
            color: None,
            captain_id: members[0].to_owned(),
            voice_channel_id: None,
            thread_id: None,
            members: members.iter().map(|id| Member { user_id: (*id).to_owned(), role: Role::Titulaire }).collect(),
        }
    }

    fn set(ids: &[&str]) -> HashSet<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }

    #[test]
    fn watchers_hear_about_teammates_who_start_playing() {
        let teams = [team("Rats", &["a", "b", "c"]), team("Loups", &["d", "e"])];
        let watchers = set(&["a", "c", "d"]);
        let started = vec!["b".to_owned()];
        let mut alerts = watch_alerts(&started, &teams, &watchers, &HashSet::new(), &HashMap::new(), at(1, 20));
        alerts.sort();
        // Les abonnés de l'équipe de b, pas ceux des autres équipes.
        assert_eq!(alerts, [("a".to_owned(), "b".to_owned()), ("c".to_owned(), "b".to_owned())]);

        // Un abonné déjà en jeu n'est pas prévenu ; on ne se prévient pas soi-même.
        let alerts = watch_alerts(&started, &teams, &set(&["a", "b"]), &set(&["a"]), &HashMap::new(), at(1, 20));
        assert!(alerts.is_empty());
    }

    #[test]
    fn a_teammate_coming_back_soon_is_not_announced_twice() {
        let teams = [team("Rats", &["a", "b"])];
        let started = vec!["b".to_owned()];
        let last = HashMap::from([(("a".to_owned(), "b".to_owned()), at(1, 20))]);
        // Session relancée dans l'heure (déconnexion brève) : pas de second message.
        assert!(
            watch_alerts(
                &started,
                &teams,
                &set(&["a"]),
                &HashSet::new(),
                &last,
                DbTime(at(1, 20).0 + chrono::Duration::minutes(30))
            )
            .is_empty()
        );
        // Plus tard, c'est une nouvelle session de jeu : le message repart.
        assert_eq!(watch_alerts(&started, &teams, &set(&["a"]), &HashSet::new(), &last, at(1, 22)).len(), 1);
    }
}
