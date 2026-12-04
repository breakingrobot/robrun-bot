//! Ouverture et wipe d'un serveur de jeu, d'après ROB RUN Status.
//!
//! Données : ROB RUN Status (robrunstatus.com), CC BY 4.0. Une requête par
//! minute au plus : on n'interroge qu'à la déclaration d'un serveur de jeu, et
//! toujours par [`super::limiter::lookup`].

use crate::util::http;
use crate::util::time::DbTime;
use anyhow::{Context as _, Result};
use chrono::TimeZone as _;
use serde::Deserialize;
use std::time::Duration;

const URL: &str = "https://robrunstatus.com/api/server-estimate";
const TIMEOUT: Duration = Duration::from_secs(10);

/// Ce que ROB RUN Status sait d'un serveur de jeu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Estimate {
    pub opened: DbTime,
    pub wipe: DbTime,
    /// Dates lues dans la liste du jeu, et non déduites de signalements.
    pub exact: bool,
}

#[derive(Deserialize)]
struct Body {
    #[serde(default)]
    known: bool,
    #[serde(default)]
    exact: bool,
    /// Secondes Unix.
    #[serde(default)]
    opened: Option<i64>,
    #[serde(default)]
    next_wipe: Option<i64>,
}

/// Lit une réponse ; `None` pour un serveur de jeu que personne n'a signalé.
pub fn parse(body: &str) -> Result<Option<Estimate>> {
    let body: Body = serde_json::from_str(body).context("réponse de ROB RUN Status illisible")?;
    let time = |seconds: Option<i64>| seconds.and_then(|s| chrono::Utc.timestamp_opt(s, 0).single()).map(DbTime);
    Ok(match (body.known, time(body.opened), time(body.next_wipe)) {
        (true, Some(opened), Some(wipe)) if wipe > opened => Some(Estimate { opened, wipe, exact: body.exact }),
        _ => None,
    })
}

/// Estimation pour un serveur de jeu (identifiant canonique `EU-0 1810`).
pub async fn fetch(server_id: &str) -> Result<Option<Estimate>> {
    let body = http::client()
        .get(URL)
        .query(&[("id", server_id)])
        .timeout(TIMEOUT)
        .send()
        .await
        .context("ROB RUN Status injoignable")?
        .error_for_status()
        .context("ROB RUN Status a refusé la requête")?
        .text()
        .await
        .context("réponse de ROB RUN Status interrompue")?;
    parse(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unix(seconds: i64) -> DbTime {
        DbTime(chrono::Utc.timestamp_opt(seconds, 0).unwrap())
    }

    #[test]
    fn reads_the_opening_and_wipe_of_a_known_server() {
        let body = r#"{"known":true,"exact":true,"raided":true,"id":"EU-0 5568","opened":1795813581,
            "next_wipe":1796418381,"src":"game_list","opened_ms":1795813581000,"next_wipe_ms":1796418381000}"#;
        let estimate = parse(body).unwrap().unwrap();
        assert_eq!(estimate, Estimate { opened: unix(1_795_813_581), wipe: unix(1_796_418_381), exact: true });
    }

    #[test]
    fn a_server_nobody_reported_has_no_estimate() {
        let body = r#"{"known":false,"reason":"not_reported","id":"EU-0 1810"}"#;
        assert_eq!(parse(body).unwrap(), None);
    }

    #[test]
    fn a_broken_answer_is_an_error() {
        assert!(parse("<html>").is_err());
        // Connu, mais sans dates : rien d'exploitable.
        assert_eq!(parse(r#"{"known":true,"id":"EU-0 1810"}"#).unwrap(), None);
        // Wipe avant l'ouverture : incohérent, donc ignoré.
        assert_eq!(parse(r#"{"known":true,"opened":1796418381,"next_wipe":1795813581}"#).unwrap(), None);
    }
}
