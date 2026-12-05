//! Frein des messages d'accueil : lors d'une vague d'arrivées (ou de départs),
//! au plus [`MAX`] messages par [`WINDOW_SECS`] secondes, par serveur et par
//! sens. Au-delà, plus de message à l'unité : le salon ne se noie pas et le bot
//! ne fait pas la queue derrière la limite de débit de Discord.

use std::collections::VecDeque;

/// Messages permis dans la fenêtre.
pub const MAX: usize = 5;
/// Fenêtre glissante, en secondes.
pub const WINDOW_SECS: i64 = 30;

/// Sens d'un message d'accueil : chacun a son propre compteur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Way {
    Arrival,
    Departure,
}

/// Compteur d'un serveur pour un sens : instants (secondes Unix) des messages
/// envoyés dans la fenêtre, et messages retenus depuis le dernier envoyé.
#[derive(Clone, Debug, Default)]
pub struct Burst {
    sent: VecDeque<i64>,
    held: u64,
}

impl Burst {
    /// Un message peut-il partir à `now` ? Seuls les messages admis comptent.
    pub fn admit(&mut self, now: i64) -> bool {
        while self.sent.front().is_some_and(|&at| now - at >= WINDOW_SECS) {
            self.sent.pop_front();
        }
        if self.sent.len() < MAX {
            self.sent.push_back(now);
            self.held = 0;
            true
        } else {
            self.held += 1;
            false
        }
    }

    /// Messages retenus depuis le dernier message admis.
    pub fn held(&self) -> u64 {
        self.held
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_messages_pass_per_thirty_seconds_then_the_rest_is_held() {
        let mut burst = Burst::default();
        let admitted: Vec<bool> = (0..8).map(|i| burst.admit(100 + i)).collect();
        assert_eq!(admitted, [true, true, true, true, true, false, false, false]);
        assert_eq!(burst.held(), 3);
        // Les refus ne prolongent pas la vague : 30 s après le premier envoi, une place se libère.
        assert!(!burst.admit(129));
        assert!(burst.admit(130));
        assert_eq!(burst.held(), 0, "remis à zéro par un message admis");
        assert!(burst.admit(131));
        assert!(!burst.admit(131), "fenêtre glissante : 102 à 104, 130 et 131 occupent les cinq places");
        // Après un calme de 30 s, tout repart.
        assert!((0..5).all(|i| burst.admit(200 + i)));
    }
}
