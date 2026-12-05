//! Appels à l'API web de Steam (clé `STEAM_API_KEY`).
//!
//! `GetPlayerSummaries` accepte 100 comptes par appel et ne renvoie le jeu en
//! cours que pour les profils publics. `GetOwnedGames` donne le temps de jeu
//! du compte sur ROB RUN, un compte par appel, si les « détails de jeu » du
//! profil sont publics.
//!
//! La clé voyage dans l'adresse : toutes les requêtes passent par [`fetch`],
//! qui la retire des erreurs avant qu'elles n'atteignent les journaux.

use super::{APP_ID, State};
use crate::util::http;
use anyhow::{Context as _, Result};
use serde::Deserialize;
use std::time::Duration;

const BASE: &str = "https://api.steampowered.com";
const TIMEOUT: Duration = Duration::from_secs(10);
/// Comptes par appel à `GetPlayerSummaries`.
pub const BATCH: usize = 100;

/// Corps de la réponse de Steam. reqwest joint l'adresse, donc la clé, à ses
/// erreurs : elle en est retirée (`without_url`) à chaque étape, pour que
/// `tracing::warn!(?error)` n'affiche jamais `STEAM_API_KEY`.
async fn fetch(request: reqwest::RequestBuilder) -> Result<String> {
    request
        .timeout(TIMEOUT)
        .send()
        .await
        .map_err(reqwest::Error::without_url)
        .context("Steam injoignable")?
        .error_for_status()
        .map_err(|error| {
            let refusal = error.status().is_some_and(|status| matches!(status.as_u16(), 401 | 403 | 429));
            let error = anyhow::Error::new(error.without_url());
            if refusal { error.context(Refused) } else { error.context("Steam a répondu par une erreur") }
        })?
        .text()
        .await
        .map_err(reqwest::Error::without_url)
        .context("réponse de Steam interrompue")
}

/// Steam refuse la clé ou limite les appels (401, 403, 429).
#[derive(Debug)]
pub struct Refused;

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Steam a refusé la requête (clé STEAM_API_KEY ou limite d'appels)")
    }
}

impl std::error::Error for Refused {}

/// L'erreur vient d'un [`Refused`] : inutile d'insister avant le passage
/// suivant. Les autres erreurs (réseau, autre statut, réponse illisible)
/// tiennent à la requête.
pub fn refused(error: &anyhow::Error) -> bool {
    error.is::<Refused>()
}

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
        let request = http::client()
            .get(format!("{BASE}/ISteamUser/GetPlayerSummaries/v2/"))
            .query(&[("key", key), ("steamids", &batch.join(","))]);
        let body = fetch(request).await?;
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
    let request = http::client()
        .get(format!("{BASE}/ISteamUser/ResolveVanityURL/v1/"))
        .query(&[("key", key), ("vanityurl", name)]);
    parse_vanity(&fetch(request).await?)
}

/// Temps de jeu de ROB RUN sur le compte, selon `GetOwnedGames`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owned {
    /// Minutes de jeu depuis toujours et sur les 2 dernières semaines.
    Played { total_minutes: i64, recent_minutes: i64 },
    /// Jeu jamais lancé : un jeu gratuit n'apparaît qu'une fois joué.
    Absent,
    /// Réponse vide (détails de jeu du profil privés), ou jeu sans temps total
    /// (option Steam « garder mon temps de jeu total privé »).
    Private,
}

#[derive(Deserialize)]
struct OwnedEnvelope {
    response: OwnedBody,
}

#[derive(Deserialize)]
struct OwnedBody {
    #[serde(default)]
    game_count: Option<i64>,
    /// Parfois `null` : comme une liste vide.
    #[serde(default)]
    games: Option<Vec<OwnedGame>>,
}

#[derive(Deserialize)]
struct OwnedGame {
    appid: u64,
    /// Absent quand le joueur garde son temps de jeu total privé.
    #[serde(default)]
    playtime_forever: Option<i64>,
    /// Absent quand le jeu n'a pas été lancé depuis 2 semaines.
    #[serde(default)]
    playtime_2weeks: i64,
}

pub fn parse_owned_games(body: &str) -> Result<Owned> {
    let envelope: OwnedEnvelope = serde_json::from_str(body).context("réponse de Steam illisible")?;
    let games = envelope.response.games.unwrap_or_default();
    // Hypothèse : `{}` (sans `game_count`) veut dire détails de jeu privés,
    // `{"game_count":0}` jeu jamais lancé.
    if envelope.response.game_count.is_none() && games.is_empty() {
        return Ok(Owned::Private);
    }
    let Some(game) = games.iter().find(|game| game.appid.to_string() == APP_ID) else { return Ok(Owned::Absent) };
    Ok(match game.playtime_forever {
        Some(total_minutes) => Owned::Played { total_minutes, recent_minutes: game.playtime_2weeks },
        None => Owned::Private,
    })
}

/// Temps de jeu de ROB RUN sur un compte (jeu gratuit : `include_played_free_games`).
pub async fn owned_playtime(key: &str, steam_id: &str) -> Result<Owned> {
    let request = http::client().get(format!("{BASE}/IPlayerService/GetOwnedGames/v1/")).query(&[
        ("key", key),
        ("steamid", steam_id),
        ("appids_filter[0]", APP_ID),
        ("include_played_free_games", "1"),
    ]);
    parse_owned_games(&fetch(request).await?)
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

    #[test]
    fn reads_the_playtime_of_rob_run() {
        let body = r#"{"response":{"game_count":1,"games":[{"appid":4262460,"playtime_forever":1234,
            "playtime_2weeks":56,"playtime_windows_forever":1234,"rtime_last_played":1764950400}]}}"#;
        assert_eq!(parse_owned_games(body).unwrap(), Owned::Played { total_minutes: 1234, recent_minutes: 56 });
    }

    #[test]
    fn no_recent_playtime_means_zero_for_two_weeks() {
        let body = r#"{"response":{"game_count":1,"games":[{"appid":4262460,"playtime_forever":600}]}}"#;
        assert_eq!(parse_owned_games(body).unwrap(), Owned::Played { total_minutes: 600, recent_minutes: 0 });
    }

    #[test]
    fn a_game_never_launched_is_absent() {
        assert_eq!(parse_owned_games(r#"{"response":{"game_count":0}}"#).unwrap(), Owned::Absent);
        // Filtre ignoré par Steam : un autre jeu seul ne compte pas.
        let other = r#"{"response":{"game_count":1,"games":[{"appid":252490,"playtime_forever":9000}]}}"#;
        assert_eq!(parse_owned_games(other).unwrap(), Owned::Absent);
    }

    #[test]
    fn an_empty_answer_means_private_game_details() {
        assert_eq!(parse_owned_games(r#"{"response":{}}"#).unwrap(), Owned::Private);
        assert!(parse_owned_games("<html>").is_err());
    }

    #[test]
    fn null_games_and_a_hidden_total() {
        // `"games": null` se lit comme une liste vide.
        assert_eq!(parse_owned_games(r#"{"response":{"game_count":0,"games":null}}"#).unwrap(), Owned::Absent);
        assert_eq!(parse_owned_games(r#"{"response":{"games":null}}"#).unwrap(), Owned::Private);
        // Jeu présent sans `playtime_forever` (« garder mon temps de jeu total privé ») : privé, pas zéro.
        let hidden = r#"{"response":{"game_count":1,"games":[{"appid":4262460,"playtime_2weeks":30}]}}"#;
        assert_eq!(parse_owned_games(hidden).unwrap(), Owned::Private);
    }

    /// Client sans mandataire : la requête reste sur la machine.
    fn local() -> reqwest::Client {
        reqwest::Client::builder().no_proxy().build().expect("client de test")
    }

    /// Serveur local qui répond `status` à toute requête.
    async fn answering(status: u16) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app =
            axum::Router::new().fallback(move || async move { axum::http::StatusCode::from_u16(status).unwrap() });
        tokio::spawn(async move { axum::serve(listener, app).await });
        format!("http://{address}/")
    }

    #[tokio::test]
    async fn the_key_never_shows_in_an_error() {
        let unreachable = fetch(local().get("http://127.0.0.1:1/").query(&[("key", "SECRET")])).await.unwrap_err();
        assert!(!format!("{unreachable:?}").contains("SECRET"), "{unreachable:?}");
        assert!(!format!("{unreachable:#}").contains("SECRET"), "{unreachable:#}");
        assert!(!refused(&unreachable), "réseau : pas un refus de la clé");

        for (status, halts) in [(401, true), (403, true), (429, true), (400, false), (500, false), (503, false)] {
            let url = answering(status).await;
            let error = fetch(local().get(url).query(&[("key", "SECRET")])).await.unwrap_err();
            assert!(!format!("{error:?}").contains("SECRET"), "{status} : {error:?}");
            assert!(!format!("{error:#}").contains("SECRET"), "{status} : {error:#}");
            assert_eq!(refused(&error), halts, "{status}");
        }
        assert_eq!(fetch(local().get(answering(200).await)).await.unwrap(), "");
    }
}
