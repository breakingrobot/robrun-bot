//! Une requête par minute au plus vers ROB RUN Status, pour tout le bot
//! (condition d'usage du service), avec la dernière réponse gardée quelques
//! minutes par serveur de jeu : redemander le même serveur ne coûte rien.

use super::estimate::{self, Estimate};
use anyhow::Result;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

/// Écart minimal entre deux requêtes.
pub const SPACING: Duration = Duration::from_secs(60);
/// Durée de vie d'une réponse gardée.
pub const CACHE_TTL: Duration = Duration::from_secs(5 * 60);

/// Ce que le limiteur autorise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permit {
    /// Réponse récente pour ce serveur de jeu, sans requête.
    Cached(Option<Estimate>),
    /// La requête peut partir : la place de la minute est prise.
    Go,
    /// Une requête est partie il y a moins d'une minute : attendre tant.
    Wait(Duration),
}

#[derive(Default)]
pub struct Limiter {
    last_request: Option<Instant>,
    cache: HashMap<String, (Instant, Option<Estimate>)>,
}

impl Limiter {
    /// Demande une estimation pour `server_id` à l'instant `now`. `Go` réserve
    /// aussitôt la minute : deux demandes simultanées ne partent pas toutes deux.
    pub fn acquire(&mut self, server_id: &str, now: Instant) -> Permit {
        self.cache.retain(|_, (at, _)| now.saturating_duration_since(*at) < CACHE_TTL);
        if let Some((_, estimate)) = self.cache.get(server_id) {
            return Permit::Cached(*estimate);
        }
        if let Some(last) = self.last_request {
            let elapsed = now.saturating_duration_since(last);
            if elapsed < SPACING {
                return Permit::Wait(SPACING - elapsed);
            }
        }
        self.last_request = Some(now);
        Permit::Go
    }

    /// Garde une réponse reçue (un serveur inconnu aussi : c'est une réponse).
    pub fn store(&mut self, server_id: &str, now: Instant, estimate: Option<Estimate>) {
        self.cache.insert(server_id.to_owned(), (now, estimate));
    }
}

static LIMITER: LazyLock<Mutex<Limiter>> = LazyLock::new(Mutex::default);

fn limiter() -> std::sync::MutexGuard<'static, Limiter> {
    LIMITER.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Résultat d'une demande d'estimation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lookup {
    /// `None` : serveur de jeu que personne n'a signalé.
    Answer(Option<Estimate>),
    /// Limite atteinte : réessayer dans ce délai.
    Busy(Duration),
}

/// Estimation de ROB RUN Status pour un serveur de jeu, dans la limite d'une
/// requête par minute pour tout le bot.
pub async fn lookup(server_id: &str) -> Result<Lookup> {
    let permit = limiter().acquire(server_id, Instant::now());
    match permit {
        Permit::Cached(estimate) => Ok(Lookup::Answer(estimate)),
        Permit::Wait(left) => Ok(Lookup::Busy(left)),
        Permit::Go => {
            let estimate = estimate::fetch(server_id).await?;
            limiter().store(server_id, Instant::now(), estimate);
            Ok(Lookup::Answer(estimate))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::time::DbTime;

    fn estimate() -> Estimate {
        use chrono::TimeZone as _;
        let at = |day| DbTime(chrono::Utc.with_ymd_and_hms(2026, 12, day, 17, 0, 0).unwrap());
        Estimate { opened: at(1), wipe: at(8), exact: false }
    }

    #[test]
    fn one_request_per_minute_for_the_whole_bot() {
        let mut limiter = Limiter::default();
        let start = Instant::now();
        assert_eq!(limiter.acquire("EU-0 1810", start), Permit::Go);
        // Même pendant la requête, une autre demande attend sa minute.
        assert_eq!(
            limiter.acquire("EU-0 2000", start + Duration::from_secs(20)),
            Permit::Wait(Duration::from_secs(40))
        );
        assert_eq!(limiter.acquire("EU-0 1810", start + Duration::from_secs(59)), Permit::Wait(Duration::from_secs(1)));
        assert_eq!(limiter.acquire("EU-0 2000", start + SPACING), Permit::Go);
    }

    #[test]
    fn a_recent_answer_is_served_from_the_cache() {
        let mut limiter = Limiter::default();
        let start = Instant::now();
        assert_eq!(limiter.acquire("EU-0 1810", start), Permit::Go);
        limiter.store("EU-0 1810", start, Some(estimate()));
        limiter.store("EU-0 2000", start, None);
        // Dans la minute : la réponse gardée, sans attendre.
        let soon = start + Duration::from_secs(10);
        assert_eq!(limiter.acquire("EU-0 1810", soon), Permit::Cached(Some(estimate())));
        assert_eq!(limiter.acquire("EU-0 2000", soon), Permit::Cached(None));
        // Réponse périmée : une nouvelle requête.
        assert_eq!(limiter.acquire("EU-0 1810", start + CACHE_TTL), Permit::Go);
    }
}
