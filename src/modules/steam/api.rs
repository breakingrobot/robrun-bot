//! Appels à l'API web de Steam (clé `STEAM_API_KEY`).
//!
//! `GetPlayerSummaries` accepte 100 comptes par appel et ne renvoie le jeu en
//! cours que pour les profils publics.

use super::{APP_ID, State};
use crate::util::http;
use anyhow::{Context as _, Result};
use serde::Deserialize;
use std::time::Duration;

const BASE: &str = "https://api.steampowered.com";
const TIMEOUT: Duration = Duration::from_secs(10);
/// Comptes par appel à `GetPlayerSummaries`.
pub const BATCH: usize = 100;

/// Ce que Steam renvoie pour un compte.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Summary {
    #[serde(rename = "steamid")]
    pub steam_id: String,
    #[serde(rename = "personaname", default)]
    pub persona_name: String,
    #[serde(rename = "avatarfull", default)]
    pub avatar_url: Option<String>,
    /// 0 : hors ligne (ou invisible).
    #[serde(rename = "personastate", default)]
    persona_state: u8,
    /// 3 : profil public.
    #[serde(rename = "communityvisibilitystate", default)]
    visibility: u8,
    #[serde(rename = "gameid", default)]
    game_id: Option<String>,
    #[serde(rename = "gameextrainfo", default)]
    game_name: Option<String>,
}

impl Summary {
    pub fn state(&self) -> State {
        if self.visibility != 3 {
            return State::Private;
        }
        match self.game_id.as_deref() {
            Some(APP_ID) => State::InGame,
            Some(_) => State::Other(self.game_name.clone().unwrap_or_default()),
            None if self.persona_state != 0 => State::Online,
            None => State::Offline,
        }
    }
}

#[derive(Deserialize)]
struct SummariesEnvelope {
    response: SummariesBody,
}

#[derive(Deserialize)]
struct SummariesBody {
    #[serde(default)]
    players: Vec<Summary>,
}

pub fn parse_summaries(body: &str) -> Result<Vec<Summary>> {
    let envelope: SummariesEnvelope = serde_json::from_str(body).context("réponse de Steam illisible")?;
    Ok(envelope.response.players)
}

/// État des comptes demandés. Un compte inconnu de Steam est absent du résultat.
pub async fn summaries(key: &str, steam_ids: &[String]) -> Result<Vec<Summary>> {
    let mut found = Vec::with_capacity(steam_ids.len());
    for batch in steam_ids.chunks(BATCH) {
        let body = http::client()
            .get(format!("{BASE}/ISteamUser/GetPlayerSummaries/v2/"))
            .query(&[("key", key), ("steamids", &batch.join(","))])
            .timeout(TIMEOUT)
            .send()
            .await
            .context("Steam injoignable")?
            .error_for_status()
            .context("Steam a refusé la requête (clé STEAM_API_KEY ?)")?
            .text()
            .await?;
        found.extend(parse_summaries(&body)?);
    }
    Ok(found)
}

#[derive(Deserialize)]
struct VanityEnvelope {
    response: VanityBody,
}

#[derive(Deserialize)]
struct VanityBody {
    #[serde(default)]
    steamid: Option<String>,
}

pub fn parse_vanity(body: &str) -> Result<Option<String>> {
    let envelope: VanityEnvelope = serde_json::from_str(body).context("réponse de Steam illisible")?;
    Ok(envelope.response.steamid.filter(|id| super::is_steam_id(id)))
}

/// SteamID64 d'un nom personnalisé, `None` s'il n'existe pas.
pub async fn resolve_vanity(key: &str, name: &str) -> Result<Option<String>> {
    let body = http::client()
        .get(format!("{BASE}/ISteamUser/ResolveVanityURL/v1/"))
        .query(&[("key", key), ("vanityurl", name)])
        .timeout(TIMEOUT)
        .send()
        .await
        .context("Steam injoignable")?
        .error_for_status()
        .context("Steam a refusé la requête (clé STEAM_API_KEY ?)")?
        .text()
        .await?;
    parse_vanity(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = r#"{"response":{"players":[
        {"steamid":"76561198000000001","communityvisibilitystate":3,"personaname":"Robot","personastate":1,
         "avatarfull":"https://avatars.steamstatic.com/a_full.jpg","gameid":"4262460","gameextrainfo":"ROB RUN"},
        {"steamid":"76561198000000002","communityvisibilitystate":3,"personaname":"Dokker","personastate":3,
         "gameid":"252490","gameextrainfo":"Rust"},
        {"steamid":"76561198000000003","communityvisibilitystate":3,"personaname":"Mzx","personastate":1},
        {"steamid":"76561198000000004","communityvisibilitystate":3,"personaname":"Koppo","personastate":0},
        {"steamid":"76561198000000005","communityvisibilitystate":1,"personaname":"Xian","personastate":0}
    ]}}"#;

    #[test]
    fn reads_the_state_of_each_account() {
        let players = parse_summaries(BODY).unwrap();
        let states: Vec<State> = players.iter().map(Summary::state).collect();
        assert_eq!(states, [State::InGame, State::Other("Rust".into()), State::Online, State::Offline, State::Private]);
        assert_eq!(players[0].persona_name, "Robot");
        assert_eq!(players[0].avatar_url.as_deref(), Some("https://avatars.steamstatic.com/a_full.jpg"));
    }

    #[test]
    fn a_private_profile_hides_its_game() {
        let body = r#"{"response":{"players":[{"steamid":"76561198000000001","communityvisibilitystate":1,
            "personaname":"x","personastate":1,"gameid":"4262460"}]}}"#;
        assert_eq!(parse_summaries(body).unwrap()[0].state(), State::Private);
    }

    #[test]
    fn empty_and_broken_answers() {
        assert!(parse_summaries(r#"{"response":{}}"#).unwrap().is_empty());
        assert!(parse_summaries("<html>").is_err());
    }

    #[test]
    fn resolves_vanity_names() {
        let found = r#"{"response":{"steamid":"76561198000000001","success":1}}"#;
        assert_eq!(parse_vanity(found).unwrap().as_deref(), Some("76561198000000001"));
        let missing = r#"{"response":{"success":42,"message":"No match"}}"#;
        assert_eq!(parse_vanity(missing).unwrap(), None);
    }
}
