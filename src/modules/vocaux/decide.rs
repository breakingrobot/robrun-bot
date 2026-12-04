//! Décision des vocaux à la demande, sans Discord : à partir d'un changement
//! d'état vocal et de ce que le bot sait déjà, que faire ?

use crate::util::time::DbTime;

/// Délai pendant lequel un vocal tout juste créé n'est pas supprimé, même
/// vide : le membre n'y a peut-être pas encore été déplacé.
pub const GRACE_SECONDS: i64 = 30;

/// Vocal créé par le bot, avec le nombre de personnes qui s'y trouvent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Room {
    pub channel_id: String,
    pub occupants: usize,
    pub created_at: DbTime,
}

/// Droit d'ouvrir un vocal à la demande.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Allowed,
    /// Niveau insuffisant (`vocal.creer`) ou hors du clan.
    NotAllowed,
    /// Pas de compte Steam lié.
    NoSteam,
}

/// Ce que le bot sait au moment du changement.
pub struct Situation<'a> {
    /// Salon où se trouve maintenant la personne (`None` : plus en vocal).
    pub current: Option<&'a str>,
    /// Salon d'entrée réglé.
    pub hub: Option<&'a str>,
    /// Catégorie des vocaux à la demande réglée.
    pub category_set: bool,
    /// Droit de la personne, évalué seulement si elle vient d'entrer dans le salon d'entrée.
    pub access: Access,
    /// Vocaux à la demande du serveur.
    pub rooms: &'a [Room],
    pub now: DbTime,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Créer un vocal et y déplacer la personne.
    Create,
    /// Refuser l'ouverture et l'expliquer.
    Refuse(Access),
    /// Supprimer ce vocal vide.
    Delete(String),
}

/// La personne vient-elle d'entrer dans le salon d'entrée ?
pub fn joined_hub(current: Option<&str>, hub: Option<&str>) -> bool {
    current.is_some() && current == hub
}

/// Vocaux à supprimer : vides, et créés depuis plus que le délai de grâce.
pub fn empty_rooms(rooms: &[Room], now: DbTime) -> Vec<String> {
    let grace = chrono::Duration::seconds(GRACE_SECONDS);
    rooms
        .iter()
        .filter(|room| room.occupants == 0 && now.0 - room.created_at.0 >= grace)
        .map(|room| room.channel_id.clone())
        .collect()
}

/// Décide des actions pour un changement d'état vocal.
pub fn decide(situation: &Situation<'_>) -> Vec<Action> {
    let mut actions = Vec::new();
    if situation.category_set && joined_hub(situation.current, situation.hub) {
        actions.push(match situation.access {
            Access::Allowed => Action::Create,
            refused => Action::Refuse(refused),
        });
    }
    actions.extend(empty_rooms(situation.rooms, situation.now).into_iter().map(Action::Delete));
    actions
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone as _;

    fn at(second: u32) -> DbTime {
        DbTime(chrono::Utc.with_ymd_and_hms(2026, 12, 4, 21, 0, second).unwrap())
    }

    fn room(channel: &str, occupants: usize, created: u32) -> Room {
        Room { channel_id: channel.into(), occupants, created_at: at(created) }
    }

    fn situation<'a>(current: Option<&'a str>, access: Access, rooms: &'a [Room]) -> Situation<'a> {
        Situation { current, hub: Some("hub"), category_set: true, access, rooms, now: at(59) }
    }

    #[test]
    fn joining_the_hub_opens_a_room() {
        assert_eq!(decide(&situation(Some("hub"), Access::Allowed, &[])), [Action::Create]);
        assert!(joined_hub(Some("hub"), Some("hub")));
        assert!(!joined_hub(None, None));
        assert!(!joined_hub(Some("autre"), Some("hub")));
    }

    #[test]
    fn without_steam_or_rank_the_room_is_refused() {
        assert_eq!(decide(&situation(Some("hub"), Access::NoSteam, &[])), [Action::Refuse(Access::NoSteam)]);
        assert_eq!(decide(&situation(Some("hub"), Access::NotAllowed, &[])), [Action::Refuse(Access::NotAllowed)]);
    }

    #[test]
    fn nothing_opens_without_hub_or_category() {
        let no_category = Situation { category_set: false, ..situation(Some("hub"), Access::Allowed, &[]) };
        assert!(decide(&no_category).is_empty());
        let no_hub = Situation { hub: None, ..situation(Some("hub"), Access::Allowed, &[]) };
        assert!(decide(&no_hub).is_empty());
        // Un autre salon que l'entrée : rien à ouvrir.
        assert!(decide(&situation(Some("general"), Access::Allowed, &[])).is_empty());
    }

    #[test]
    fn empty_rooms_are_deleted_after_the_grace_delay() {
        let rooms = [room("vide", 0, 0), room("occupe", 2, 0), room("neuf", 0, 50)];
        assert_eq!(decide(&situation(None, Access::Allowed, &rooms)), [Action::Delete("vide".into())]);
        assert_eq!(empty_rooms(&rooms, at(59)), ["vide"]);
        // Une fois le délai passé, le vocal neuf resté vide part aussi.
        let later = DbTime(at(50).0 + chrono::Duration::seconds(GRACE_SECONDS));
        assert_eq!(empty_rooms(&rooms, later), ["vide", "neuf"]);
    }

    #[test]
    fn opening_and_cleaning_happen_together() {
        let rooms = [room("vide", 0, 0)];
        assert_eq!(
            decide(&situation(Some("hub"), Access::Allowed, &rooms)),
            [Action::Create, Action::Delete("vide".into())]
        );
    }
}
