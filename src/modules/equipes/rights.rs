//! Qui peut faire quoi sur une équipe : le staff (`equipe.gerer`) sur toutes,
//! le capitaine sur la sienne seulement, pour quelques gestes.

use super::service::Team;

/// Geste sur une équipe existante.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeamAction<'a> {
    /// Changer le nom et la couleur.
    Edit,
    /// Nommer un autre capitaine.
    SetCaptain,
    /// Retirer ce membre de l'équipe.
    Remove(&'a str),
    /// Supprimer l'équipe.
    Delete,
}

/// La personne qui agit.
#[derive(Clone, Copy, Debug)]
pub struct Actor<'a> {
    pub user: &'a str,
    /// Détient `equipe.gerer`.
    pub staff: bool,
}

/// `actor` peut-il faire `action` sur `team` ?
pub fn allowed(actor: Actor<'_>, team: &Team, action: TeamAction<'_>) -> bool {
    if actor.staff {
        return true;
    }
    if team.captain_id != actor.user {
        return false;
    }
    match action {
        TeamAction::Edit | TeamAction::SetCaptain => true,
        TeamAction::Remove(user) => user != actor.user && team.members.iter().any(|m| m.user_id == user),
        TeamAction::Delete => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::equipes::service::{Member, Role};

    fn alpha() -> Team {
        Team {
            id: "t1".into(),
            cycle_id: "c1".into(),
            name: "Alpha".into(),
            color: None,
            captain_id: "cap".into(),
            voice_channel_id: None,
            thread_id: None,
            members: vec![
                Member { user_id: "cap".into(), role: Role::Titulaire },
                Member { user_id: "u2".into(), role: Role::Titulaire },
                Member { user_id: "sub".into(), role: Role::Remplacant },
            ],
        }
    }

    const ALL: [TeamAction<'static>; 5] = [
        TeamAction::Edit,
        TeamAction::SetCaptain,
        TeamAction::Remove("u2"),
        TeamAction::Remove("sub"),
        TeamAction::Delete,
    ];

    #[test]
    fn the_staff_may_do_anything_on_any_team() {
        let staff = Actor { user: "lead", staff: true };
        assert!(ALL.into_iter().all(|action| allowed(staff, &alpha(), action)));
    }

    #[test]
    fn the_captain_runs_their_own_team_but_cannot_delete_it() {
        let captain = Actor { user: "cap", staff: false };
        let team = alpha();
        assert!(allowed(captain, &team, TeamAction::Edit));
        assert!(allowed(captain, &team, TeamAction::SetCaptain));
        assert!(allowed(captain, &team, TeamAction::Remove("u2")));
        assert!(allowed(captain, &team, TeamAction::Remove("sub")));
        assert!(!allowed(captain, &team, TeamAction::Delete));
        // Se retirer soi-même, c'est quitter l'équipe : pas par ce geste.
        assert!(!allowed(captain, &team, TeamAction::Remove("cap")));
        // Retirer quelqu'un qui n'est pas de l'équipe n'a pas de sens.
        assert!(!allowed(captain, &team, TeamAction::Remove("ailleurs")));
    }

    #[test]
    fn the_captain_of_another_team_or_a_plain_member_may_not() {
        let team = alpha();
        for actor in [
            Actor { user: "u2", staff: false },
            Actor { user: "sub", staff: false },
            Actor { user: "autre-capitaine", staff: false },
        ] {
            assert!(ALL.into_iter().all(|action| !allowed(actor, &team, action)), "{}", actor.user);
        }
    }
}
