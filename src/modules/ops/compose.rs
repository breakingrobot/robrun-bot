//! Composition d'une op par trios entiers : pour chaque équipe du cycle, qui
//! vient, combien de places manquent et qui proposer pour les combler.
//!
//! Une équipe complète d'abord son trio avec ses propres remplaçants qui
//! viennent ; les places encore libres reçoivent des propositions prises,
//! dans l'ordre, parmi la réserve puis les membres qui viennent sans équipe.
//! Une équipe dont personne ne vient n'en reçoit pas : elle est absente.

use super::Status;
use crate::modules::equipes::service::{Role, Team};
use crate::modules::steam::panel::TRIO;
use std::collections::{HashMap, HashSet};

/// Ligne d'une équipe dans la composition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeamLine {
    pub team_id: String,
    pub name: String,
    /// Titulaires et leur réponse (aucune : `None`).
    pub titulaires: Vec<(String, Option<Status>)>,
    /// Remplaçants de l'équipe qui viennent et prennent une place du trio.
    pub fill: Vec<String>,
    /// Places encore libres dans le trio.
    pub missing: usize,
    /// Membres proposés pour ces places.
    pub suggested: Vec<String>,
}

impl TeamLine {
    /// Trio entier sans proposition extérieure.
    pub fn complete(&self) -> bool {
        self.missing == 0
    }

    /// Personne de l'équipe ne vient.
    pub fn absent(&self) -> bool {
        self.coming() == 0
    }

    fn coming(&self) -> usize {
        self.titulaires.iter().filter(|(_, status)| status.is_some_and(Status::coming)).count() + self.fill.len()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Composition {
    pub teams: Vec<TeamLine>,
    /// Trios nécessaires pour l'effectif de l'op (`None` : effectif libre).
    pub needed_trios: Option<usize>,
    /// Membres qui viennent sans place dans un trio ni proposition.
    pub free: Vec<String>,
}

impl Composition {
    pub fn complete_trios(&self) -> usize {
        self.teams.iter().filter(|team| team.complete()).count()
    }
}

/// Compose l'op. `reserve` est dans l'ordre d'inscription, `responses` donne la
/// réponse de chaque membre qui a répondu, `coming_order` l'ordre des réponses
/// (les premiers à répondre sont proposés en premier).
pub fn compose(
    teams: &[Team],
    reserve: &[String],
    responses: &HashMap<String, Status>,
    coming_order: &[String],
    size: Option<u8>,
) -> Composition {
    let coming = |user: &str| responses.get(user).is_some_and(|status| status.coming());
    let mut placed: HashSet<&str> = HashSet::new();
    let mut lines: Vec<TeamLine> = teams
        .iter()
        .map(|team| {
            let titulaires: Vec<(String, Option<Status>)> = team
                .members
                .iter()
                .filter(|m| m.role == Role::Titulaire)
                .map(|m| (m.user_id.clone(), responses.get(&m.user_id).copied()))
                .collect();
            let present = titulaires.iter().filter(|(_, s)| s.is_some_and(Status::coming)).count();
            let fill: Vec<String> = team
                .members
                .iter()
                .filter(|m| m.role == Role::Remplacant && coming(&m.user_id))
                .map(|m| m.user_id.clone())
                .take(TRIO.saturating_sub(present))
                .collect();
            TeamLine {
                team_id: team.id.clone(),
                name: team.name.clone(),
                missing: TRIO.saturating_sub(present + fill.len()),
                titulaires,
                fill,
                suggested: Vec::new(),
            }
        })
        .collect();
    for line in &lines {
        placed.extend(line.titulaires.iter().map(|(user, _)| user.as_str()));
        placed.extend(line.fill.iter().map(String::as_str));
    }

    // Réserve d'abord, puis les membres sans équipe, dans l'ordre des réponses.
    // Un remplaçant d'une autre équipe reste libre pour la sienne : pas proposé.
    let in_a_team: HashSet<&str> =
        teams.iter().flat_map(|team| team.members.iter().map(|m| m.user_id.as_str())).collect();
    let mut pool: Vec<&str> = reserve.iter().map(String::as_str).filter(|user| coming(user)).collect();
    pool.extend(
        coming_order
            .iter()
            .map(String::as_str)
            .filter(|user| coming(user) && !in_a_team.contains(user) && !reserve.iter().any(|r| r == user)),
    );
    pool.retain(|user| !placed.contains(user));
    let mut pool = pool.into_iter();
    for line in lines.iter_mut().filter(|line| !line.absent()) {
        line.suggested = pool.by_ref().take(line.missing).map(str::to_owned).collect();
    }
    let free = pool.map(str::to_owned).collect();
    Composition { teams: lines, needed_trios: size.map(|size| usize::from(size).div_ceil(TRIO)), free }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::equipes::service::Member;

    fn team(id: &str, titulaires: &[&str], remplacants: &[&str]) -> Team {
        let member = |role| move |user: &&str| Member { user_id: (*user).to_owned(), role };
        Team {
            id: id.to_owned(),
            cycle_id: "c1".to_owned(),
            name: format!("Équipe {id}"),
            color: None,
            captain_id: titulaires[0].to_owned(),
            voice_channel_id: None,
            thread_id: None,
            members: titulaires
                .iter()
                .map(member(Role::Titulaire))
                .chain(remplacants.iter().map(member(Role::Remplacant)))
                .collect(),
        }
    }

    fn answers(list: &[(&str, Status)]) -> (HashMap<String, Status>, Vec<String>) {
        let map = list.iter().map(|(user, status)| ((*user).to_owned(), *status)).collect();
        (map, list.iter().map(|(user, _)| (*user).to_owned()).collect())
    }

    #[test]
    fn a_team_fills_its_trio_with_its_own_substitutes_first() {
        let teams = [team("a", &["a1", "a2", "a3"], &["a4"])];
        let (responses, order) = answers(&[
            ("a1", Status::Present),
            ("a2", Status::Retard),
            ("a3", Status::Absent),
            ("a4", Status::Present),
        ]);
        let composition = compose(&teams, &[], &responses, &order, Some(3));
        let line = &composition.teams[0];
        assert_eq!(line.titulaires[2], ("a3".to_owned(), Some(Status::Absent)));
        assert_eq!(line.fill, ["a4"]);
        assert!(line.complete());
        assert_eq!((composition.complete_trios(), composition.needed_trios), (1, Some(1)));
    }

    #[test]
    fn missing_places_get_the_reserve_then_members_without_a_team() {
        let teams = [team("a", &["a1", "a2", "a3"], &[]), team("b", &["b1", "b2"], &["b3"])];
        let (responses, order) = answers(&[
            ("solo", Status::Present),
            ("a1", Status::Present),
            ("b1", Status::Present),
            ("r1", Status::Retard),
            ("r2", Status::Absent),
            ("late", Status::Present),
        ]);
        let reserve = ["r2".to_owned(), "r1".to_owned()];
        let composition = compose(&teams, &reserve, &responses, &order, Some(12));
        let (a, b) = (&composition.teams[0], &composition.teams[1]);
        assert_eq!((a.missing, a.suggested.as_slice()), (2, ["r1".to_owned(), "solo".to_owned()].as_slice()));
        assert_eq!((b.missing, b.suggested.as_slice()), (2, ["late".to_owned()].as_slice()));
        assert!(composition.free.is_empty());
        assert_eq!((composition.complete_trios(), composition.needed_trios), (0, Some(4)));
    }

    #[test]
    fn an_absent_team_gets_no_suggestion_and_extra_players_stay_free() {
        let teams = [team("a", &["a1", "a2", "a3"], &[])];
        let (responses, order) = answers(&[("a1", Status::Absent), ("x", Status::Present), ("y", Status::Present)]);
        let composition = compose(&teams, &[], &responses, &order, None);
        assert!(composition.teams[0].absent());
        assert!(composition.teams[0].suggested.is_empty());
        assert_eq!(composition.free, ["x", "y"]);
        assert_eq!(composition.needed_trios, None);
    }

    #[test]
    fn a_substitute_of_another_team_is_not_offered_elsewhere() {
        let teams = [team("a", &["a1"], &[]), team("b", &["b1", "b2", "b3"], &["b4"])];
        let (responses, order) = answers(&[("a1", Status::Present), ("b4", Status::Present)]);
        let composition = compose(&teams, &[], &responses, &order, None);
        assert!(composition.teams[0].suggested.is_empty());
        // L'équipe b ne vient pas : son remplaçant comble sa propre place mais reste seul.
        assert_eq!(composition.teams[1].fill, ["b4"]);
    }
}
