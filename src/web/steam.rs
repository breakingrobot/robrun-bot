//! Connexion Steam sur le site (OpenID 2.0) : la voie normale pour lier son
//! compte, qui prouve que le membre en est bien le propriétaire.
//!
//! `GET /auth/steam?serveur=…` envoie la personne connectée (connexion Discord)
//! chez Steam ; Steam la renvoie sur `GET /auth/steam/retour` avec une
//! assertion signée, que le bot fait confirmer par Steam (`check_authentication`)
//! avant de lier le SteamID64 lu dans `openid.claimed_id`.
//!
//! Contre la falsification de requête, un nonce voyage dans `return_to` (signé
//! par Steam) et dans un cookie signé lié au membre et au serveur.

use super::{MaybeViewer, auth};
use crate::{
    context::{Context, Ctx},
    modules::steam::service::{self, LinkOutcome, NewLink},
};
use axum::{
    extract::{Query, State},
    http::{HeaderMap, header},
    response::{IntoResponse, Redirect, Response},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use futures_util::future::BoxFuture;
use ring::rand::SecureRandom as _;
use serde::Deserialize;
use std::sync::Arc;
use twilight_model::id::{Id, marker::GuildMarker};

const OP_ENDPOINT: &str = "https://steamcommunity.com/openid/login";
const NS: &str = "http://specs.openid.net/auth/2.0";
const IDENTIFIER_SELECT: &str = "http://specs.openid.net/auth/2.0/identifier_select";
const CLAIMED_PREFIX: &str = "https://steamcommunity.com/openid/id/";
const STATE_COOKIE: &str = "steam_state";
/// Durée laissée pour se connecter chez Steam.
const STATE_SECONDS: i64 = 600;

// ---------------------------------------------------------------------------
// OpenID, sans réseau

/// Adresse de connexion Steam qui revient sur `return_to`.
pub fn login_url(realm: &str, return_to: &str) -> String {
    let params = [
        ("openid.ns", NS),
        ("openid.mode", "checkid_setup"),
        ("openid.return_to", return_to),
        ("openid.realm", realm),
        ("openid.identity", IDENTIFIER_SELECT),
        ("openid.claimed_id", IDENTIFIER_SELECT),
    ];
    let query: Vec<String> = params.iter().map(|(key, value)| format!("{key}={}", auth::url_encode(value))).collect();
    format!("{OP_ENDPOINT}?{}", query.join("&"))
}

/// Assertion de Steam lue dans les paramètres du retour, pas encore confirmée.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assertion {
    pub steam_id: String,
    /// Paramètres à renvoyer à Steam pour confirmation (`check_authentication`).
    pub check_form: Vec<(String, String)>,
}

/// Lit le retour de Steam. Refuse une réponse incomplète, une autre adresse de
/// retour que celle attendue, ou une identité qui n'est pas un compte Steam.
pub fn read_assertion(params: &[(String, String)], expected_return_to: &str) -> Result<Assertion, &'static str> {
    let get = |key: &str| params.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
    // Un paramètre répété : la valeur lue ici pourrait ne pas être celle que Steam confirme.
    let repeated = |(index, (key, _)): (usize, &(String, String))| {
        key.starts_with("openid.") && params[..index].iter().any(|(k, _)| k == key)
    };
    if params.iter().enumerate().any(repeated) {
        return Err("paramètre OpenID en double");
    }
    if get("openid.ns") != Some(NS) || get("openid.mode") != Some("id_res") {
        return Err("réponse OpenID incomplète ou annulée");
    }
    if get("openid.op_endpoint") != Some(OP_ENDPOINT) {
        return Err("fournisseur OpenID inattendu");
    }
    if get("openid.return_to") != Some(expected_return_to) {
        return Err("adresse de retour inattendue");
    }
    let (Some(claimed), Some(identity), Some(signed), Some(_sig)) =
        (get("openid.claimed_id"), get("openid.identity"), get("openid.signed"), get("openid.sig"))
    else {
        return Err("réponse OpenID incomplète");
    };
    let signed: Vec<&str> = signed.split(',').collect();
    if ["claimed_id", "identity", "return_to", "response_nonce", "op_endpoint"].iter().any(|f| !signed.contains(f)) {
        return Err("champs non signés");
    }
    if claimed != identity {
        return Err("identité incohérente");
    }
    let steam_id = claimed.strip_prefix(CLAIMED_PREFIX).filter(|id| crate::modules::steam::is_steam_id(id));
    let Some(steam_id) = steam_id else {
        return Err("identité étrangère à Steam");
    };
    let check_form = params
        .iter()
        .filter(|(key, _)| key.starts_with("openid."))
        .map(|(key, value)| {
            let value = if key == "openid.mode" { "check_authentication" } else { value.as_str() };
            (key.clone(), value.to_owned())
        })
        .collect();
    Ok(Assertion { steam_id: steam_id.to_owned(), check_form })
}

/// Réponse de `check_authentication` (lignes `clé:valeur`) : l'assertion est-elle valide ?
pub fn is_valid(body: &str) -> bool {
    body.lines().any(|line| line.trim() == "is_valid:true")
}

// ---------------------------------------------------------------------------
// Confirmation auprès de Steam (couture remplaçable dans les tests)

/// Envoie le formulaire de confirmation à Steam et renvoie sa réponse brute.
/// Les tests en posent une autre en extension de requête : jamais d'appel à Steam.
#[derive(Clone)]
pub struct SteamCheck(pub Arc<CheckFn>);

/// Formulaire OpenID → réponse brute de Steam.
pub type CheckFn = dyn Fn(Vec<(String, String)>) -> BoxFuture<'static, anyhow::Result<String>> + Send + Sync;

impl SteamCheck {
    fn steam() -> Self {
        Self(Arc::new(|form| Box::pin(check_authentication(form))))
    }
}

async fn check_authentication(form: Vec<(String, String)>) -> anyhow::Result<String> {
    Ok(crate::util::http::client()
        .post(OP_ENDPOINT)
        .timeout(std::time::Duration::from_secs(15))
        .form(&form)
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?)
}

// ---------------------------------------------------------------------------
// Routes

/// Adresse de retour attendue pour ce serveur et ce nonce.
fn return_to(public: &str, guild_id: Id<GuildMarker>, nonce: &str) -> String {
    format!("{public}/auth/steam/retour?serveur={guild_id}&etat={nonce}")
}

/// Page du serveur sur le site, avec l'issue de la liaison (`steam=lie`…).
fn outcome(guild_id: Id<GuildMarker>, code: &str) -> Response {
    Redirect::to(&format!("/serveurs/{guild_id}?steam={code}")).into_response()
}

#[derive(Deserialize)]
pub struct StartQuery {
    serveur: Option<String>,
}

fn parse_guild(raw: Option<&str>) -> Option<Id<GuildMarker>> {
    raw?.trim().parse::<u64>().ok().and_then(Id::new_checked)
}

/// `GET /auth/steam?serveur=…` : départ vers la connexion Steam.
pub async fn start(
    State(ctx): State<Context>,
    MaybeViewer(viewer): MaybeViewer,
    Query(query): Query<StartQuery>,
) -> Response {
    let (true, Some(public)) = (auth::enabled(&ctx), auth::public_url(&ctx)) else {
        return Redirect::to("/?connexion=indisponible").into_response();
    };
    let Some(guild_id) = parse_guild(query.serveur.as_deref()) else {
        return Redirect::to("/").into_response();
    };
    let Some(viewer) = viewer else {
        return Redirect::to(&auth::login_href(&format!("/auth/steam?serveur={guild_id}"))).into_response();
    };
    let mut nonce = [0u8; 24];
    if ring::rand::SystemRandom::new().fill(&mut nonce).is_err() {
        return axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    let nonce = B64.encode(nonce);
    let state = auth::sign(&ctx, format!("{nonce}\n{guild_id}\n{}", viewer.id).as_bytes());
    let mut response = Redirect::to(&login_url(public, &return_to(public, guild_id, &nonce))).into_response();
    response.headers_mut().append(header::SET_COOKIE, auth::set_cookie(&ctx, STATE_COOKIE, &state, STATE_SECONDS));
    response
}

/// `GET /auth/steam/retour` : vérifie l'assertion de Steam et lie le compte.
pub async fn callback(
    State(ctx): State<Context>,
    MaybeViewer(viewer): MaybeViewer,
    check: Option<axum::Extension<SteamCheck>>,
    headers: HeaderMap,
    Query(params): Query<Vec<(String, String)>>,
) -> Response {
    let get = |key: &str| params.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
    let Some(guild_id) = parse_guild(get("serveur")) else {
        return Redirect::to("/").into_response();
    };
    let code = match link_from_steam(&ctx, viewer, check.map(|e| e.0), &headers, &params, guild_id).await {
        Ok(code) => code,
        Err(error) => {
            tracing::warn!(?error, %guild_id, "liaison Steam par le site impossible");
            "erreur"
        }
    };
    let mut response = outcome(guild_id, code);
    response.headers_mut().append(header::SET_COOKIE, auth::set_cookie(&ctx, STATE_COOKIE, "", 0));
    response
}

/// Issue de la liaison, en code court pour le site : `lie`, `refuse`, `pris`, `non-membre`.
async fn link_from_steam(
    ctx: &Ctx,
    viewer: Option<super::Viewer>,
    check: Option<SteamCheck>,
    headers: &HeaderMap,
    params: &[(String, String)],
    guild_id: Id<GuildMarker>,
) -> anyhow::Result<&'static str> {
    let (Some(viewer), Some(public)) = (viewer, auth::public_url(ctx)) else {
        return Ok("refuse");
    };
    if !ctx.config.is_guild_allowed(guild_id) {
        return Ok("refuse");
    }
    let Some(stored) = auth::cookie(headers, STATE_COOKIE).and_then(|value| auth::verify(ctx, value)) else {
        return Ok("refuse");
    };
    let stored = String::from_utf8_lossy(&stored).into_owned();
    let mut parts = stored.split('\n');
    let (Some(nonce), Some(guild), Some(user)) = (parts.next(), parts.next(), parts.next()) else {
        return Ok("refuse");
    };
    let etat = params.iter().find(|(k, _)| k == "etat").map(|(_, v)| v.as_str());
    if etat != Some(nonce) || guild != guild_id.to_string() || user != viewer.id.to_string() {
        return Ok("refuse");
    }
    let assertion = match read_assertion(params, &return_to(public, guild_id, nonce)) {
        Ok(assertion) => assertion,
        Err(reason) => {
            tracing::info!(reason, user = %viewer.id, "retour Steam refusé");
            return Ok("refuse");
        }
    };
    let check = check.unwrap_or_else(SteamCheck::steam);
    if !is_valid(&(check.0)(assertion.check_form).await?) {
        tracing::info!(user = %viewer.id, "assertion Steam non confirmée");
        return Ok("refuse");
    }
    if !crate::modules::permissions::in_group(ctx, guild_id, viewer.id).await? {
        return Ok("non-membre");
    }
    let user = viewer.id.to_string();
    let new =
        NewLink { guild: &guild_id.to_string(), user: &user, steam_id: &assertion.steam_id, verified: true, by: &user };
    match service::link(&ctx.db, new).await? {
        LinkOutcome::TakenBy(holder) => {
            tracing::info!(user = %viewer.id, %holder, "compte Steam déjà lié à un autre membre");
            Ok("pris")
        }
        LinkOutcome::Linked => {
            tracing::info!(user = %viewer.id, %guild_id, "compte Steam lié par le site");
            crate::modules::steam::changed(ctx, &guild_id.to_string()).await;
            Ok("lie")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RETURN_TO: &str = "https://bot.example/auth/steam/retour?serveur=10&etat=abc";
    const STEAM_ID: &str = "76561198000000001";

    /// Retour de Steam tel qu'il arrive, pour `claimed`.
    fn steam_answer(claimed: &str, return_to: &str) -> Vec<(String, String)> {
        [
            ("openid.ns", NS),
            ("openid.mode", "id_res"),
            ("openid.op_endpoint", OP_ENDPOINT),
            ("openid.claimed_id", claimed),
            ("openid.identity", claimed),
            ("openid.return_to", return_to),
            ("openid.response_nonce", "2026-12-05T18:00:00Zabc"),
            ("openid.assoc_handle", "1234567890"),
            ("openid.signed", "signed,op_endpoint,claimed_id,identity,return_to,response_nonce,assoc_handle"),
            ("openid.sig", "c2lnbmF0dXJl"),
        ]
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
    }

    #[test]
    fn reads_the_steam_id_from_the_claimed_identity() {
        let claimed = format!("{CLAIMED_PREFIX}{STEAM_ID}");
        let assertion = read_assertion(&steam_answer(&claimed, RETURN_TO), RETURN_TO).unwrap();
        assert_eq!(assertion.steam_id, STEAM_ID);
        // Renvoyé tel quel à Steam, sauf le mode.
        let mode = assertion.check_form.iter().find(|(k, _)| k == "openid.mode").unwrap();
        assert_eq!(mode.1, "check_authentication");
        assert_eq!(assertion.check_form.len(), 10);
    }

    #[test]
    fn refuses_incomplete_or_foreign_answers() {
        let claimed = format!("{CLAIMED_PREFIX}{STEAM_ID}");
        let answer = steam_answer(&claimed, RETURN_TO);
        let without = |key: &str| answer.iter().filter(|(k, _)| k != key).cloned().collect::<Vec<_>>();
        for key in ["openid.sig", "openid.claimed_id", "openid.signed", "openid.mode", "openid.op_endpoint"] {
            assert!(read_assertion(&without(key), RETURN_TO).is_err(), "{key}");
        }
        // Identité d'un autre fournisseur, ou qui n'est pas un compte individuel.
        for foreign in ["https://evil.example/openid/id/76561198000000001", "https://steamcommunity.com/openid/id/123"]
        {
            assert!(read_assertion(&steam_answer(foreign, RETURN_TO), RETURN_TO).is_err(), "{foreign}");
        }
        // Retour prévu pour un autre serveur ou un autre nonce.
        let other = "https://bot.example/auth/steam/retour?serveur=11&etat=abc";
        assert!(read_assertion(&steam_answer(&claimed, other), RETURN_TO).is_err());
        // Paramètre répété : la valeur lue pourrait ne pas être celle que Steam confirme.
        let other_account = format!("{CLAIMED_PREFIX}76561198000000009");
        for key in ["openid.claimed_id", "openid.identity", "openid.signed", "openid.return_to"] {
            let mut doubled = vec![(key.to_owned(), other_account.clone())];
            doubled.extend(answer.clone());
            assert!(read_assertion(&doubled, RETURN_TO).is_err(), "{key} en tête");
            doubled.rotate_left(1);
            assert!(read_assertion(&doubled, RETURN_TO).is_err(), "{key} en queue");
        }
        // Annulation chez Steam.
        let mut cancelled = answer.clone();
        cancelled[1].1 = "cancel".into();
        assert!(read_assertion(&cancelled, RETURN_TO).is_err());
    }

    #[test]
    fn reads_the_confirmation_from_steam() {
        assert!(is_valid("ns:http://specs.openid.net/auth/2.0\nis_valid:true\n"));
        assert!(!is_valid("ns:http://specs.openid.net/auth/2.0\nis_valid:false\n"));
        assert!(!is_valid(""));
    }

    #[test]
    fn the_login_address_points_to_steam() {
        let url = login_url("https://bot.example", RETURN_TO);
        assert!(url.starts_with("https://steamcommunity.com/openid/login?openid.ns="));
        assert!(url.contains("openid.mode=checkid_setup"));
        assert!(url.contains("openid.return_to=https%3A//bot.example/auth/steam/retour%3Fserveur%3D10%26etat%3Dabc"));
    }

    // -----------------------------------------------------------------------
    // Routes, par le routeur complet sur une base temporaire

    mod routes {
        use super::*;
        use crate::{
            config::{Config, WebConfig},
            context::Ctx,
        };
        use axum::{
            body::Body,
            http::{HeaderValue, Request, StatusCode, Uri},
        };
        use std::collections::HashMap;
        use tower::ServiceExt as _;

        const MEMBER: u64 = 42;

        struct App {
            ctx: Context,
            dir: std::path::PathBuf,
        }

        impl Drop for App {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.dir);
            }
        }

        /// Site avec connexion, membre 42 du clan sur le serveur 10 (rôle membre en cache).
        async fn app() -> App {
            let dir = std::env::temp_dir().join(format!("steam-web-test-{}", uuid::Uuid::new_v4()));
            let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
            let config = Config {
                token: "token-de-test".into(),
                guild_whitelist: Vec::new(),
                database_path: dir.join("bot.db"),
                deploy_commands: false,
                web: WebConfig {
                    port: None,
                    public_url: Some("https://bot.example".into()),
                    client_secret: Some("secret".into()),
                    ui_dir: dir.join("ui"),
                },
                steam_api_key: None,
            };
            let ctx = Arc::new(Ctx {
                http: twilight_http::Client::new(config.token.clone()),
                config,
                cache: twilight_cache_inmemory::DefaultInMemoryCache::new(),
                db,
                application_id: Id::new(1),
                bot_user_id: Id::new(2),
                bot_username: "bot".into(),
                modmail: None,
                message_content: false,
                shard_senders: std::sync::OnceLock::new(),
                events: crate::events::EventBus::default(),
                health: crate::health::Health::default(),
            });
            crate::modules::permissions::service::set_member_role(&ctx.db, "10", Some("1")).await.unwrap();
            let member: twilight_model::gateway::payload::incoming::MemberAdd =
                serde_json::from_value(serde_json::json!({
                    "guild_id": "10",
                    "user": { "id": MEMBER.to_string(), "username": "elodie", "discriminator": "0", "avatar": null },
                    "roles": ["1"],
                    "joined_at": null,
                    "deaf": false,
                    "mute": false,
                    "flags": 0
                }))
                .unwrap();
            ctx.cache.update(&twilight_gateway::Event::MemberAdd(Box::new(member)));
            App { ctx, dir }
        }

        /// Confirmation de Steam remplacée : répond `answer`, après avoir vérifié le formulaire.
        fn steam_says(answer: &'static str) -> SteamCheck {
            SteamCheck(Arc::new(move |form| {
                Box::pin(async move {
                    assert!(form.contains(&("openid.mode".to_owned(), "check_authentication".to_owned())));
                    Ok(answer.to_owned())
                })
            }))
        }

        impl App {
            async fn send(&self, request: Request<Body>, check: SteamCheck) -> (StatusCode, HeaderMap) {
                let router = crate::web::app(self.ctx.clone()).layer(axum::Extension(check));
                let response = router.oneshot(request).await.unwrap();
                (response.status(), response.headers().clone())
            }

            /// Départ vers Steam : renvoie le cookie d'état et l'adresse de retour prévue.
            async fn start(&self) -> (String, String) {
                let request = Request::get("/auth/steam?serveur=10")
                    .header(header::COOKIE, session_cookie(&self.ctx))
                    .body(Body::empty())
                    .unwrap();
                let (status, headers) = self.send(request, steam_says("is_valid:true")).await;
                assert_eq!(status, StatusCode::SEE_OTHER);
                let location: Uri = headers[header::LOCATION].to_str().unwrap().parse().unwrap();
                assert_eq!(location.host(), Some("steamcommunity.com"));
                let Query(query) = Query::<HashMap<String, String>>::try_from_uri(&location).unwrap();
                let state = headers[header::SET_COOKIE].to_str().unwrap().split(';').next().unwrap().to_owned();
                (state, query["openid.return_to"].clone())
            }

            /// Retour de Steam pour `steam_id`, avec ou sans le cookie d'état.
            async fn callback(&self, state: Option<&str>, return_to: &str, check: SteamCheck) -> String {
                let claimed = format!("{CLAIMED_PREFIX}{STEAM_ID}");
                let openid: Vec<String> = steam_answer(&claimed, return_to)
                    .iter()
                    .map(|(k, v)| format!("{k}={}", crate::web::auth::url_encode(v)))
                    .collect();
                let path = return_to.strip_prefix("https://bot.example").unwrap();
                let mut cookies = session_cookie(&self.ctx);
                if let Some(state) = state {
                    cookies.push_str(&format!("; {state}"));
                }
                let request = Request::get(format!("{path}&{}", openid.join("&")))
                    .header(header::COOKIE, HeaderValue::from_str(&cookies).unwrap())
                    .body(Body::empty())
                    .unwrap();
                let (status, headers) = self.send(request, check).await;
                assert_eq!(status, StatusCode::SEE_OTHER);
                headers[header::LOCATION].to_str().unwrap().to_owned()
            }
        }

        fn session_cookie(ctx: &Ctx) -> String {
            crate::web::auth::test_session_cookie(ctx, Id::new(MEMBER), "Elodie")
        }

        #[tokio::test]
        async fn steam_confirms_and_the_member_is_linked() {
            let app = app().await;
            let (state, return_to) = app.start().await;
            assert!(return_to.starts_with("https://bot.example/auth/steam/retour?serveur=10&etat="));

            let location = app.callback(Some(&state), &return_to, steam_says("ns:x\nis_valid:true\n")).await;
            assert_eq!(location, "/serveurs/10?steam=lie");
            let link = service::link_of(&app.ctx.db, "10", &MEMBER.to_string()).await.unwrap().unwrap();
            assert_eq!((link.steam_id.as_str(), link.verified), (STEAM_ID, true), "compte prouvé");
        }

        #[tokio::test]
        async fn an_unconfirmed_or_forged_return_links_nothing() {
            let app = app().await;
            let (state, return_to) = app.start().await;
            // Steam ne confirme pas l'assertion.
            let location = app.callback(Some(&state), &return_to, steam_says("is_valid:false")).await;
            assert_eq!(location, "/serveurs/10?steam=refuse");
            // Sans le cookie d'état (lien envoyé par quelqu'un d'autre).
            let location = app.callback(None, &return_to, steam_says("is_valid:true")).await;
            assert_eq!(location, "/serveurs/10?steam=refuse");
            // Nonce inventé.
            let forged = return_to.split("&etat=").next().unwrap().to_owned() + "&etat=autre";
            let location = app.callback(Some(&state), &forged, steam_says("is_valid:true")).await;
            assert_eq!(location, "/serveurs/10?steam=refuse");
            assert!(service::link_of(&app.ctx.db, "10", &MEMBER.to_string()).await.unwrap().is_none());
        }

        #[tokio::test]
        async fn an_account_taken_by_another_member_is_refused() {
            let app = app().await;
            let other = NewLink { guild: "10", user: "43", steam_id: STEAM_ID, verified: true, by: "43" };
            service::link(&app.ctx.db, other).await.unwrap();
            let (state, return_to) = app.start().await;
            let location = app.callback(Some(&state), &return_to, steam_says("is_valid:true")).await;
            assert_eq!(location, "/serveurs/10?steam=pris");
            assert!(service::link_of(&app.ctx.db, "10", &MEMBER.to_string()).await.unwrap().is_none());
        }

        #[tokio::test]
        async fn without_discord_login_the_start_asks_to_log_in() {
            let app = app().await;
            let request = Request::get("/auth/steam?serveur=10").body(Body::empty()).unwrap();
            let (status, headers) = app.send(request, steam_says("is_valid:true")).await;
            assert_eq!(status, StatusCode::SEE_OTHER);
            assert_eq!(headers[header::LOCATION], "/login?next=/auth/steam%3Fserveur%3D10");
        }
    }
}
