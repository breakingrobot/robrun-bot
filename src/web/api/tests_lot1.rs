//! Tests des routes du lot 1 : routeur complet sur une base temporaire, avec
//! un serveur Discord et ses membres posés dans le cache du bot.

use super::*;
use crate::{
    config::{Config, WebConfig},
    modules::{
        cycle::service::{self as cycles, NewCycle, Opened, WipeSource},
        equipes::service::{self as equipes, NewTeam, Role},
        permissions::service::{self as permissions, Rank},
        steam::{State as SteamState, service as steam},
    },
};
use axum::body::Body;
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt as _;

/// Serveur Discord des tests ; 11 : un autre serveur, dont personne n'est membre.
pub(super) const GUILD: u64 = 10;
pub(super) const OTHER_GUILD: u64 = 11;
/// Rôles des rangs.
const SOLDAT: u64 = 100;
const LIEUTENANT: u64 = 200;
const LEAD: u64 = 300;

/// Membres du serveur : identifiant, nom, rôles.
const PEOPLE: &[(u64, &str, &[u64])] = &[
    (42, "Elodie", &[SOLDAT]),
    (43, "Bruno", &[SOLDAT]),
    (44, "Chloé", &[SOLDAT]),
    (45, "Lina", &[LIEUTENANT]),
    (46, "Marc", &[LEAD]),
    // Sur le serveur, sans rang.
    (47, "Visiteur", &[]),
];

const STEAM: [&str; 6] = [
    "76561198000000042",
    "76561198000000043",
    "76561198000000044",
    "76561198000000045",
    "76561198000000046",
    "76561198000000047",
];

pub(super) struct App {
    pub(super) ctx: Context,
    dir: std::path::PathBuf,
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn user_json(id: u64, name: &str) -> Value {
    json!({ "id": id.to_string(), "username": name, "global_name": name, "avatar": null, "discriminator": "0" })
}

fn role_json(id: u64, name: &str) -> Value {
    json!({
        "id": id.to_string(), "name": name, "color": 0, "hoist": false, "managed": false, "mentionable": false,
        "permissions": "0", "position": 1, "flags": 0,
        "colors": { "primary_color": 0, "secondary_color": null, "tertiary_color": null }
    })
}

/// @everyone : voir les salons (1024), comme sur un serveur ordinaire.
fn everyone_json() -> Value {
    let mut role = role_json(GUILD, "@everyone");
    role["permissions"] = json!("1024");
    role
}

fn guild_event() -> twilight_model::gateway::payload::incoming::GuildCreate {
    let members: Vec<Value> = PEOPLE
        .iter()
        .map(|(id, name, roles)| {
            json!({
                "user": user_json(*id, name),
                "roles": roles.iter().map(|r| r.to_string()).collect::<Vec<_>>(),
                "joined_at": "2026-01-01T00:00:00.000000+00:00",
                "deaf": false, "mute": false, "flags": 0
            })
        })
        .collect();
    let guild = json!({
        "id": GUILD.to_string(), "name": "Clan", "owner_id": "1", "afk_timeout": 300,
        "default_message_notifications": 0, "explicit_content_filter": 0, "features": [], "mfa_level": 0,
        "nsfw_level": 0, "preferred_locale": "fr", "premium_tier": 0, "verification_level": 0,
        "system_channel_flags": 0, "emojis": [], "channels": [], "threads": [], "voice_states": [],
        "presences": [], "stickers": [], "stage_instances": [], "premium_progress_bar_enabled": false, "member_count": PEOPLE.len(), "large": false, "unavailable": false,
        "joined_at": "2026-01-01T00:00:00.000000+00:00",
        "roles": [everyone_json(), role_json(SOLDAT, "Soldat"), role_json(LIEUTENANT, "Lieutenant"), role_json(LEAD, "Lead")],
        "members": members
    });
    twilight_model::gateway::payload::incoming::GuildCreate::Available(serde_json::from_value(guild).unwrap())
}

impl App {
    pub(super) async fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("api-lot1-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        let config = Config {
            token: "token-de-test".into(),
            guild_whitelist: Vec::new(),
            database_path: dir.join("bot.db"),
            deploy_commands: false,
            web: WebConfig {
                port: None,
                public_url: Some("https://bot.example".to_owned()),
                client_secret: Some("secret".to_owned()),
                ui_dir: dir.join("ui"),
            },
            steam_api_key: None,
        };
        let cache = twilight_cache_inmemory::DefaultInMemoryCache::new();
        cache.update(&guild_event());
        let ctx = Arc::new(Ctx {
            http: twilight_http::Client::new(config.token.clone()),
            config,
            cache,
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
        let gid = GUILD.to_string();
        permissions::set_member_role(&ctx.db, &gid, Some(&SOLDAT.to_string())).await.unwrap();
        permissions::set_rank_role(&ctx.db, &gid, Rank::Grade, Some(&LIEUTENANT.to_string())).await.unwrap();
        permissions::set_rank_role(&ctx.db, &gid, Rank::Lead, Some(&LEAD.to_string())).await.unwrap();
        Self { ctx, dir }
    }

    /// Pose le bot (utilisateur 2) sur le serveur, avec le rôle `role` qui donne `permissions`.
    pub(super) fn add_bot(&self, role: u64, permissions: &str) {
        use twilight_model::gateway::payload::incoming::{MemberAdd, RoleCreate};
        let mut role_json = role_json(role, "Bot");
        role_json["managed"] = json!(true);
        role_json["permissions"] = json!(permissions);
        role_json["position"] = json!(5);
        self.ctx
            .cache
            .update(&RoleCreate { guild_id: Id::new(GUILD), role: serde_json::from_value(role_json).unwrap() });
        let member = json!({
            "guild_id": GUILD.to_string(), "user": user_json(2, "bot"), "roles": [role.to_string()],
            "joined_at": "2026-01-01T00:00:00.000000+00:00", "deaf": false, "mute": false, "flags": 0
        });
        self.ctx.cache.update(&serde_json::from_value::<MemberAdd>(member).unwrap());
    }

    /// Donne à `user` un rôle « Gérer le serveur » (admin sans rang du clan).
    pub(super) fn grant_manage_guild(&self, user: u64) {
        use twilight_model::gateway::payload::incoming::{MemberUpdate, RoleCreate};
        const ADMIN: u64 = 900;
        let (_, name, roles) = PEOPLE.iter().find(|(id, ..)| *id == user).expect("membre des tests");
        let mut role = role_json(ADMIN, "Admin");
        role["permissions"] = json!("32");
        let role = RoleCreate { guild_id: Id::new(GUILD), role: serde_json::from_value(role).unwrap() };
        self.ctx.cache.update(&role);
        let mut ids: Vec<String> = roles.iter().map(u64::to_string).collect();
        ids.push(ADMIN.to_string());
        let member = json!({
            "guild_id": GUILD.to_string(), "user": user_json(user, name), "roles": ids,
            "joined_at": "2026-01-01T00:00:00.000000+00:00", "deaf": false, "mute": false, "flags": 0
        });
        self.ctx.cache.update(&serde_json::from_value::<MemberUpdate>(member).unwrap());
    }

    pub(super) fn db(&self) -> &sqlx::SqlitePool {
        &self.ctx.db
    }

    pub(super) async fn send(&self, request: axum::http::Request<Body>) -> (StatusCode, Value) {
        let response = crate::web::app(self.ctx.clone()).oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    pub(super) fn cookie(&self, user: u64) -> String {
        auth::test_session_cookie(&self.ctx, Id::new(user), "Test")
    }

    /// Lecture par `user`.
    pub(super) async fn get(&self, user: u64, uri: &str) -> (StatusCode, Value) {
        let request = axum::http::Request::get(uri).header(header::COOKIE, self.cookie(user)).body(Body::empty());
        self.send(request.unwrap()).await
    }

    /// Écriture par `user`, avec les en-têtes CSRF.
    pub(super) async fn write(&self, user: u64, method: Method, uri: &str, body: Value) -> (StatusCode, Value) {
        let request = axum::http::Request::builder()
            .method(method)
            .uri(uri)
            .header(header::COOKIE, self.cookie(user))
            .header(header::CONTENT_TYPE, "application/json")
            .header("x-requested-with", "fetch")
            .body(Body::from(body.to_string()));
        self.send(request.unwrap()).await
    }

    /// Écriture sans l'en-tête `X-Requested-With`.
    pub(super) async fn write_without_csrf(&self, user: u64, method: Method, uri: &str, body: Value) -> StatusCode {
        let request = axum::http::Request::builder()
            .method(method)
            .uri(uri)
            .header(header::COOKIE, self.cookie(user))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()));
        self.send(request.unwrap()).await.0
    }

    pub(super) async fn link(&self, user: u64) {
        let (gid, uid) = (GUILD.to_string(), user.to_string());
        let steam_id = STEAM[(user - 42) as usize];
        let new = steam::NewLink { guild: &gid, user: &uid, steam_id, verified: true, by: &uid };
        steam::link(self.db(), new).await.unwrap();
    }

    pub(super) async fn hide(&self, user: u64) {
        steam::set_hidden(self.db(), &GUILD.to_string(), &user.to_string(), true).await.unwrap();
    }

    /// Le membre est vu en jeu depuis `minutes` minutes.
    pub(super) async fn playing(&self, user: u64, minutes: i64) {
        let (gid, uid) = (GUILD.to_string(), user.to_string());
        let start = DbTime(DbTime::now().0 - jiff::SignedDuration::from_mins(minutes));
        steam::observe(self.db(), &gid, &uid, &SteamState::InGame, start).await.unwrap();
        steam::observe(self.db(), &gid, &uid, &SteamState::InGame, DbTime::now()).await.unwrap();
    }

    /// Salon vocal posé dans le cache ; `staff` : visible des seuls Lieutenants.
    pub(super) fn voice_channel(&self, id: u64, name: &str, staff: bool) {
        let overwrites = if staff {
            json!([
                { "id": GUILD.to_string(), "type": 0, "allow": "0", "deny": "1024" },
                { "id": LIEUTENANT.to_string(), "type": 0, "allow": "1024", "deny": "0" }
            ])
        } else {
            json!([])
        };
        let channel = json!({
            "id": id.to_string(), "type": 2, "guild_id": GUILD.to_string(), "name": name, "position": 0,
            "permission_overwrites": overwrites, "bitrate": 64000, "user_limit": 0
        });
        let event = twilight_model::gateway::payload::incoming::ChannelCreate(serde_json::from_value(channel).unwrap());
        self.ctx.cache.update(&event);
    }

    /// Le membre rejoint un salon vocal (cache des états vocaux).
    pub(super) fn in_voice(&self, user: u64, channel: u64) {
        let state = json!({
            "channel_id": channel.to_string(), "guild_id": GUILD.to_string(), "user_id": user.to_string(),
            "session_id": format!("s{user}"), "deaf": false, "mute": false, "self_deaf": false, "self_mute": false,
            "self_video": false, "suppress": false, "request_to_speak_timestamp": null
        });
        let event =
            twilight_model::gateway::payload::incoming::VoiceStateUpdate(serde_json::from_value(state).unwrap());
        self.ctx.cache.update(&event);
    }

    /// Cycle en cours, ouvert hier.
    pub(super) async fn cycle(&self, server_id: &str) -> String {
        let opened = DbTime(DbTime::now().0 - jiff::SignedDuration::from_hours(30));
        let gid = GUILD.to_string();
        let new = NewCycle {
            guild: &gid,
            server_id,
            server_name: Some("Burning Peak"),
            opened_at: opened,
            wipe_at: crate::modules::cycle::wipe_after(opened),
            source: WipeSource::Computed,
            by: "46",
        };
        match cycles::open(self.db(), new, DbTime::now()).await.unwrap() {
            Opened::New(cycle) | Opened::Already(cycle) => cycle.id,
        }
    }

    /// Équipe fondée par `captain`, avec d'autres titulaires.
    pub(super) async fn team(&self, cycle_id: &str, name: &str, captain: u64, others: &[u64]) -> String {
        let (gid, cap) = (GUILD.to_string(), captain.to_string());
        let new = NewTeam { guild: &gid, cycle_id, name, color: Some(0xff0000), captain: &cap };
        let equipes::Created::Team(team) = equipes::create(self.db(), new, DbTime::now()).await.unwrap() else {
            panic!("équipe non créée");
        };
        for user in others {
            equipes::join(self.db(), &gid, &team.id, &user.to_string(), Role::Titulaire, DbTime::now()).await.unwrap();
        }
        team.id
    }

    /// Dernières actions du journal (codes).
    pub(super) async fn journal(&self) -> Vec<String> {
        let (rows, _) = crate::modules::audit::recent(self.db(), &GUILD.to_string(), None, 50, 0).await.unwrap();
        rows.into_iter().map(|row| row.action).collect()
    }
}

pub(super) fn uri(path: &str) -> String {
    format!("/api/guilds/{GUILD}{path}")
}

pub(super) fn other_uri(path: &str) -> String {
    format!("/api/guilds/{OTHER_GUILD}{path}")
}

fn ids(list: &Value, pointer: &str) -> Vec<String> {
    list.as_array().unwrap().iter().map(|item| item.pointer(pointer).unwrap().as_str().unwrap().to_owned()).collect()
}

// ---------------------------------------------------------------------------
// Accueil

#[tokio::test]
async fn the_home_page_shows_who_is_playing() {
    let app = App::new().await;
    for user in [42, 43, 44, 45] {
        app.link(user).await;
    }
    app.hide(43).await;
    for user in [42, 43, 44] {
        app.playing(user, 20).await;
    }
    let cycle = app.cycle("EU-0 1810").await;
    let team = app.team(&cycle, "Alpha", 42, &[43, 44]).await;

    // Un soldat ne voit pas le compte masqué de Bruno ; le trio n'est donc pas complet pour lui.
    let (status, body) = app.get(44, &uri("/accueil")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(ids(&body["inGame"], "/member/id"), ["44", "42"], "par nom : Chloé, Elodie");
    assert_eq!(body["inGame"][0]["team"]["id"], team.as_str());
    assert_eq!(body["inGame"][0]["steam"]["steamId"], STEAM[2]);
    assert_eq!(body["cycles"][0]["serverId"], "EU-0 1810");
    assert_eq!(body["cycles"][0]["day"], 2);
    assert!(body["cycles"][0]["secondsLeft"].as_i64().unwrap() > 0);
    assert_eq!(body["teams"][0]["players"].as_array().unwrap().len(), 2);
    assert_eq!(body["teams"][0]["trioInGame"], false);

    // Bruno se voit ; le staff (Lieutenant) voit tout le monde et le trio complet.
    let (_, body) = app.get(43, &uri("/accueil")).await;
    assert_eq!(body["inGame"].as_array().unwrap().len(), 3);
    let (_, body) = app.get(45, &uri("/accueil")).await;
    assert_eq!(ids(&body["inGame"], "/member/id"), ["43", "44", "42"]);
    assert_eq!(body["teams"][0]["trioInGame"], true);

    // Sans rang, ou sur un autre serveur : refusé.
    assert_eq!(app.get(47, &uri("/accueil")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &other_uri("/accueil")).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn players_in_voice_show_the_channel_the_viewer_may_see() {
    let app = App::new().await;
    for user in [42, 43, 44] {
        app.link(user).await;
        app.playing(user, 20).await;
    }
    app.voice_channel(500, "Salon commun", false);
    app.voice_channel(501, "QG du staff", true);
    app.in_voice(42, 500);
    app.in_voice(43, 501);

    // Par nom : Bruno (43), Chloé (44), Elodie (42).
    let (_, body) = app.get(44, &uri("/accueil")).await;
    assert_eq!(body["inGame"][2]["voice"], json!({ "channelId": "500", "name": "Salon commun" }), "{body}");
    assert_eq!(body["inGame"][1]["voice"], Value::Null, "Chloé n'est pas en vocal");
    // Un salon qu'on ne voit pas sur Discord ne se devine pas sur le site.
    assert_eq!(body["inGame"][0]["voice"], Value::Null, "{body}");
    let (_, body) = app.get(45, &uri("/accueil")).await;
    assert_eq!(body["inGame"][0]["voice"]["name"], "QG du staff", "{body}");
}

#[tokio::test]
async fn a_substitute_completes_the_trio_in_game() {
    let app = App::new().await;
    for user in [42, 43, 44] {
        app.link(user).await;
    }
    let cycle = app.cycle("EU-0 1810").await;
    let team = app.team(&cycle, "Alpha", 42, &[43]).await;
    equipes::join(app.db(), &GUILD.to_string(), &team, "44", Role::Remplacant, DbTime::now()).await.unwrap();
    for user in [42, 43, 44] {
        app.playing(user, 20).await;
    }

    // Deux titulaires et un remplaçant en jeu : le trio est là, comme sur le panneau Discord.
    let (_, body) = app.get(42, &uri("/accueil")).await;
    assert_eq!(body["teams"][0]["trioInGame"], true, "{body}");
    // Même règle sur le tableau des équipes : un trio incomplet compte ses remplaçants.
    let (status, body) = app.get(42, &uri(&format!("/cycles/{cycle}/equipes"))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["teams"][0]["full"], false, "{body}");
    assert_eq!(body["teams"][0]["trioInGame"], true, "{body}");
}

// ---------------------------------------------------------------------------
// Cycles

#[tokio::test]
async fn cycles_are_listed_for_the_clan_only() {
    let app = App::new().await;
    let running = app.cycle("EU-0 1810").await;
    let old = app.cycle("EU-0 2000").await;
    cycles::close(app.db(), &GUILD.to_string(), &old, DbTime::now()).await.unwrap();
    cycles::set_goal(app.db(), &GUILD.to_string(), 2, "Premiers braquages").await.unwrap();
    app.link(42).await;
    app.playing(42, 20).await;

    let (status, body) = app.get(42, &uri("/cycles")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(ids(&body["active"], "/id"), [running.as_str()]);
    assert_eq!(ids(&body["archive"]["items"], "/id"), [old.as_str()]);
    assert_eq!((&body["archive"]["total"], &body["archive"]["page"]), (&json!(1), &json!(1)));
    assert_eq!(body["goals"], json!([{ "day": 2, "text": "Premiers braquages" }]));
    assert_eq!(body["active"][0]["wipeSource"], "calcul");

    let (status, body) = app.get(42, &uri(&format!("/cycles/{running}"))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["cycle"]["day"], 2);
    assert_eq!(body["playtime"][0]["member"]["id"], "42");
    assert!(body["playtime"][0]["seconds"].as_i64().unwrap() >= 20 * 60);
    assert_eq!(app.get(42, &uri("/cycles/inconnu")).await.0, StatusCode::NOT_FOUND);

    // Sans rang, ou un autre serveur Discord : refusé.
    assert_eq!(app.get(47, &uri("/cycles")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &other_uri("/cycles")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &other_uri(&format!("/cycles/{running}"))).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_lead_opens_corrects_and_closes_a_cycle() {
    let app = App::new().await;
    let open = json!({ "serverId": "eu-01810", "serverName": "Burning Peak", "openedAt": "2026-12-01T17:00:00Z" });

    // Soldat : refusé ; sans en-tête CSRF : refusé ; sans heure saisie : refus explicite.
    assert_eq!(app.write(42, Method::POST, &uri("/cycles"), open.clone()).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write_without_csrf(46, Method::POST, &uri("/cycles"), open.clone()).await, StatusCode::FORBIDDEN);
    assert_eq!(app.write(46, Method::POST, &other_uri("/cycles"), open.clone()).await.0, StatusCode::FORBIDDEN);
    let (status, body) = app.write(46, Method::POST, &uri("/cycles"), json!({ "serverId": "EU-0 1810" })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body["error"].as_str().unwrap().contains("Discord"), "{body}");
    // Date hors du plausible (le wipe, ouverture + 7 jours, sortirait du calendrier) : refusée.
    for (field, far) in [("openedAt", "9999-12-30T00:00:00Z"), ("wipeAt", "0001-01-02T00:00:00Z")] {
        let open = json!({ "serverId": "eu-01810", field: far });
        assert_eq!(app.write(46, Method::POST, &uri("/cycles"), open).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    }
    // Nom trop long (40 caractères sur Discord) : refusé, rien n'est ouvert.
    let long = json!({ "serverId": "eu-01810", "serverName": "x".repeat(41), "openedAt": "2026-12-01T17:00:00Z" });
    assert_eq!(app.write(46, Method::POST, &uri("/cycles"), long).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let unreadable = json!({ "serverId": "Burning", "wipeAt": "2026-12-08T17:00:00Z" });
    assert_eq!(app.write(46, Method::POST, &uri("/cycles"), unreadable).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(app.journal().await.is_empty());

    let mut receiver = app.ctx.events.subscribe();
    let (status, body) = app.write(46, Method::POST, &uri("/cycles"), open.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!((&body["serverId"], &body["serverName"]), (&json!("EU-0 1810"), &json!("Burning Peak")));
    let id = body["id"].as_str().unwrap().to_owned();
    assert_eq!(app.journal().await, ["cycle.open"]);
    // Le panneau (et l'événement) se rafraîchit en tâche de fond : on l'attend.
    let cycles = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while let Ok(event) = receiver.recv().await {
            if event.topic.as_str() == "cycles" {
                return true;
            }
        }
        false
    });
    assert!(cycles.await.unwrap_or(false), "événement « cycles » attendu");
    // Déjà en cours sur ce serveur de jeu.
    assert_eq!(app.write(46, Method::POST, &uri("/cycles"), open).await.0, StatusCode::CONFLICT);

    // Wipe corrigé à la main.
    let wipe_path = uri(&format!("/cycles/{id}/wipe"));
    let wipe = json!({ "wipeAt": "2099-01-01T20:00:00Z" });
    assert_eq!(app.write(45, Method::PUT, &wipe_path, wipe.clone()).await.0, StatusCode::FORBIDDEN);
    let (status, body) = app.write(46, Method::PUT, &wipe_path, wipe).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!((&body["wipeAt"], &body["wipeSource"]), (&json!("2099-01-01T20:00:00Z"), &json!("manuel")));
    let before = json!({ "wipeAt": "2020-01-01T00:00:00Z" });
    assert_eq!(app.write(46, Method::PUT, &wipe_path, before).await.0, StatusCode::UNPROCESSABLE_ENTITY);

    // Clôture, une seule fois.
    let close_path = uri(&format!("/cycles/{id}/cloture"));
    let (status, body) = app.write(46, Method::POST, &close_path, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["closedAt"].is_string() && body["day"].is_null());
    assert_eq!(app.write(46, Method::POST, &close_path, json!({})).await.0, StatusCode::CONFLICT);
    assert_eq!(app.journal().await, ["cycle.close", "cycle.update", "cycle.open"]);
    let (_, body) = app.get(42, &uri("/cycles")).await;
    assert_eq!(ids(&body["archive"]["items"], "/id"), [id.as_str()]);
}

#[tokio::test]
async fn goals_and_the_vote_for_the_next_server() {
    let app = App::new().await;
    let goal = json!({ "text": "Tout dépenser avant le wipe" });
    assert_eq!(app.write(42, Method::PUT, &uri("/objectifs/7"), goal.clone()).await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        app.write_without_csrf(45, Method::PUT, &uri("/objectifs/7"), goal.clone()).await,
        StatusCode::FORBIDDEN
    );
    let (status, body) = app.write(45, Method::PUT, &uri("/objectifs/7"), goal.clone()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!([{ "day": 7, "text": "Tout dépenser avant le wipe" }]));
    assert_eq!(app.write(45, Method::PUT, &uri("/objectifs/8"), goal).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    // Même limite que la commande Discord et le panneau (100 caractères).
    let long = json!({ "text": "x".repeat(101) });
    assert_eq!(app.write(45, Method::PUT, &uri("/objectifs/1"), long).await.0, StatusCode::UNPROCESSABLE_ENTITY);

    let proposal = json!({ "serverId": "us-03324", "serverName": "Looty Bay" });
    assert_eq!(app.write(47, Method::POST, &uri("/propositions"), proposal.clone()).await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        app.write(42, Method::POST, &other_uri("/propositions"), proposal.clone()).await.0,
        StatusCode::FORBIDDEN
    );
    // Même limite que la commande Discord (40 caractères) : un nom trop long n'est pas enregistré.
    let long = json!({ "serverId": "us-03324", "serverName": "x".repeat(41) });
    assert_eq!(app.write(42, Method::POST, &uri("/propositions"), long).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, body) = app.write(42, Method::POST, &uri("/propositions"), proposal).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["proposals"][0]["serverId"], "US-0 3324");
    let id = body["proposals"][0]["id"].as_str().unwrap().to_owned();

    let (status, body) = app.write(43, Method::PUT, &uri(&format!("/propositions/{id}/vote")), json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!((&body["proposals"][0]["votes"], &body["proposals"][0]["mine"]), (&json!(1), &json!(true)));
    let (_, body) = app.get(42, &uri("/cycles")).await;
    assert_eq!(body["vote"]["proposals"][0]["mine"], false);
    let unknown = uri("/propositions/inconnue/vote");
    assert_eq!(app.write(43, Method::PUT, &unknown, json!({})).await.0, StatusCode::NOT_FOUND);
}

// ---------------------------------------------------------------------------
// Équipes

#[tokio::test]
async fn joining_a_team_needs_a_linked_steam_account() {
    let app = App::new().await;
    let cycle = app.cycle("EU-0 1810").await;
    let create = json!({ "name": "Alpha", "color": 0x00ff00 });
    let path = uri(&format!("/cycles/{cycle}/equipes"));
    let elsewhere = other_uri(&format!("/cycles/{cycle}/equipes"));

    let (status, body) = app.write(42, Method::POST, &path, create.clone()).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body["error"].as_str().unwrap().contains("Steam"), "{body}");
    assert_eq!(app.write_without_csrf(42, Method::POST, &path, create.clone()).await, StatusCode::FORBIDDEN);
    assert_eq!(app.write(47, Method::POST, &path, create.clone()).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write(42, Method::POST, &elsewhere, create.clone()).await.0, StatusCode::FORBIDDEN);

    for user in [42, 43, 45] {
        app.link(user).await;
    }
    let (status, body) = app.write(42, Method::POST, &path, create.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let team = body["teams"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(body["teams"][0]["captain"]["id"], "42");
    assert_eq!(body["me"]["titulaireOf"], team.as_str());
    assert_eq!(body["teams"][0]["canManage"], true);
    assert_eq!(app.write(42, Method::POST, &path, json!({ "name": "Bravo" })).await.0, StatusCode::CONFLICT);

    // Rejoindre : Chloé n'est pas liée, Bruno si.
    let join = |role: &str| json!({ "role": role });
    let members = uri(&format!("/equipes/{team}/membres"));
    assert_eq!(app.write(44, Method::POST, &members, join("titulaire")).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, body) = app.write(43, Method::POST, &members, join("titulaire")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(ids(&body["teams"][0]["titulaires"], "/member/id"), ["42", "43"]);
    assert_eq!(body["teams"][0]["canManage"], false, "Bruno n'est pas capitaine");
    // Inscrire un autre membre : réservé au capitaine et au staff.
    let invite = json!({ "role": "remplacant", "userId": "45" });
    assert_eq!(app.write(43, Method::POST, &members, invite.clone()).await.0, StatusCode::FORBIDDEN);
    let (status, body) = app.write(42, Method::POST, &members, invite).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(ids(&body["teams"][0]["remplacants"], "/member/id"), ["45"]);

    // Lecture du tableau : membres du clan seulement.
    let (status, body) = app.get(44, &path).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["me"]["linked"], false);
    assert_eq!(app.get(47, &path).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &elsewhere).await.0, StatusCode::FORBIDDEN);
    // Rien de tout cela n'est une action du staff.
    assert!(app.journal().await.is_empty());
}

#[tokio::test]
async fn a_captain_manages_their_own_team_only() {
    let app = App::new().await;
    let cycle = app.cycle("EU-0 1810").await;
    for user in [42, 43, 44, 45] {
        app.link(user).await;
    }
    let alpha = app.team(&cycle, "Alpha", 42, &[43]).await;
    let bravo = app.team(&cycle, "Bravo", 44, &[]).await;
    let edit = |name: &str| json!({ "name": name, "color": 0x123456 });
    let (alpha_path, bravo_path) = (uri(&format!("/equipes/{alpha}")), uri(&format!("/equipes/{bravo}")));

    // Le capitaine d'Alpha renomme Alpha (sans journal), pas Bravo.
    assert_eq!(app.write(42, Method::PATCH, &alpha_path, edit("Alpha 2")).await.0, StatusCode::OK);
    assert_eq!(app.write(42, Method::PATCH, &bravo_path, edit("Volée")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write(43, Method::PATCH, &alpha_path, edit("Mutinerie")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write_without_csrf(42, Method::PATCH, &alpha_path, edit("x")).await, StatusCode::FORBIDDEN);
    assert_eq!(app.write(42, Method::PATCH, &alpha_path, edit("Bravo")).await.0, StatusCode::CONFLICT);
    assert!(app.journal().await.is_empty());

    // Capitaine : nommer, retirer.
    let captain = uri(&format!("/equipes/{alpha}/capitaine"));
    let outsider = json!({ "userId": "44" });
    assert_eq!(app.write(42, Method::PUT, &captain, outsider).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, body) = app.write(42, Method::PUT, &captain, json!({ "userId": "43" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["teams"][0]["captain"]["id"], "43");
    let remove_44 = uri(&format!("/equipes/{bravo}/membres/44"));
    assert_eq!(app.write(42, Method::DELETE, &remove_44, json!({})).await.0, StatusCode::FORBIDDEN);
    // Quitter soi-même.
    let (status, body) = app.write(42, Method::DELETE, &uri(&format!("/equipes/{alpha}/membres/42")), json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(ids(&body["teams"][0]["titulaires"], "/member/id"), ["43"]);

    // Le staff gère toutes les équipes, et cela se journalise.
    assert_eq!(app.write(46, Method::PATCH, &bravo_path, edit("Charlie")).await.0, StatusCode::OK);
    assert_eq!(app.journal().await, ["equipe.edit"]);
    // Supprimer : staff seulement.
    assert_eq!(app.write(43, Method::DELETE, &alpha_path, json!({})).await.0, StatusCode::FORBIDDEN);
    let alpha_elsewhere = other_uri(&format!("/equipes/{alpha}"));
    assert_eq!(app.write(46, Method::DELETE, &alpha_elsewhere, json!({})).await.0, StatusCode::FORBIDDEN);
    let (status, body) = app.write(46, Method::DELETE, &alpha_path, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(ids(&body["teams"], "/id"), [bravo.as_str()]);
    assert_eq!(app.journal().await, ["equipe.delete", "equipe.edit"]);
}

#[tokio::test]
async fn reserve_autofill_and_renewal() {
    let app = App::new().await;
    let cycle = app.cycle("EU-0 1810").await;
    for user in [42, 43, 44, 45] {
        app.link(user).await;
    }
    let alpha = app.team(&cycle, "Alpha", 42, &[]).await;
    equipes::set_slot(app.db(), &GUILD.to_string(), "43", "21 h - 1 h").await.unwrap();

    // Réserve : soi-même ; un autre membre, le staff.
    let reserve = uri(&format!("/cycles/{cycle}/reserve"));
    assert_eq!(app.write(42, Method::POST, &reserve, json!({})).await.0, StatusCode::CONFLICT, "déjà titulaire");
    let (status, body) = app.write(43, Method::POST, &reserve, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["reserve"][0]["member"]["id"], "43");
    assert_eq!(body["reserve"][0]["slot"], "21 h - 1 h");
    assert_eq!(app.write(43, Method::POST, &reserve, json!({ "userId": "44" })).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write(46, Method::POST, &reserve, json!({ "userId": "44" })).await.0, StatusCode::OK);
    assert_eq!(app.journal().await, ["equipe.edit"]);
    let leave_44 = uri(&format!("/cycles/{cycle}/reserve/44"));
    assert_eq!(app.write(45, Method::DELETE, &leave_44, json!({})).await.0, StatusCode::FORBIDDEN);

    // Compléter automatiquement : staff, journalisé.
    let fill = uri(&format!("/cycles/{cycle}/completion"));
    assert_eq!(app.write(42, Method::POST, &fill, json!({})).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write_without_csrf(46, Method::POST, &fill, json!({})).await, StatusCode::FORBIDDEN);
    let (status, body) = app.write(46, Method::POST, &fill, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(ids(&body["teams"][0]["titulaires"], "/member/id"), ["42", "43", "44"]);
    assert_eq!(body["teams"][0]["full"], true);
    assert_eq!(app.journal().await, ["equipe.autofill", "equipe.edit"]);

    // Reconduction par le capitaine dans le cycle suivant.
    let next = app.cycle("EU-0 2000").await;
    let renew = uri(&format!("/equipes/{alpha}/reconduction"));
    assert_eq!(app.write(43, Method::POST, &renew, json!({ "cycleId": next })).await.0, StatusCode::FORBIDDEN);
    let (status, body) = app.write(42, Method::POST, &renew, json!({ "cycleId": next })).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["cycle"]["id"], next.as_str());
    assert_eq!(body["teams"][0]["name"], "Alpha");
    assert_eq!(app.write(42, Method::POST, &renew, json!({ "cycleId": next })).await.0, StatusCode::CONFLICT);
    assert_eq!(app.journal().await[0], "equipe.renew");
}

#[tokio::test]
async fn staff_changes_to_a_team_are_journaled() {
    let app = App::new().await;
    let cycle = app.cycle("EU-0 1810").await;
    for user in [42, 43, 44] {
        app.link(user).await;
    }
    let alpha = app.team(&cycle, "Alpha", 42, &[43]).await;
    let members = uri(&format!("/equipes/{alpha}/membres"));
    let invite = json!({ "role": "titulaire", "userId": "44" });
    assert_eq!(app.write(46, Method::POST, &members, invite).await.0, StatusCode::OK);
    let captain = uri(&format!("/equipes/{alpha}/capitaine"));
    assert_eq!(app.write(46, Method::PUT, &captain, json!({ "userId": "44" })).await.0, StatusCode::OK);
    let remove = uri(&format!("/equipes/{alpha}/membres/43"));
    assert_eq!(app.write(46, Method::DELETE, &remove, json!({})).await.0, StatusCode::OK);
    assert_eq!(app.journal().await, ["equipe.edit", "equipe.edit", "equipe.edit"]);
}

/// Chaque écriture refuse une requête sans en-têtes CSRF et une requête sur un autre serveur Discord.
#[tokio::test]
async fn every_write_needs_csrf_and_the_right_guild() {
    let app = App::new().await;
    let cycle = app.cycle("EU-0 1810").await;
    app.link(42).await;
    let team = app.team(&cycle, "Alpha", 42, &[]).await;
    let writes = [
        (Method::POST, "/cycles".to_owned()),
        (Method::PUT, format!("/cycles/{cycle}/wipe")),
        (Method::POST, format!("/cycles/{cycle}/cloture")),
        (Method::PUT, "/objectifs/1".to_owned()),
        (Method::POST, "/propositions".to_owned()),
        (Method::PUT, "/propositions/x/vote".to_owned()),
        (Method::POST, format!("/cycles/{cycle}/equipes")),
        (Method::POST, format!("/cycles/{cycle}/reserve")),
        (Method::DELETE, format!("/cycles/{cycle}/reserve/42")),
        (Method::POST, format!("/cycles/{cycle}/completion")),
        (Method::PATCH, format!("/equipes/{team}")),
        (Method::DELETE, format!("/equipes/{team}")),
        (Method::POST, format!("/equipes/{team}/membres")),
        (Method::DELETE, format!("/equipes/{team}/membres/42")),
        (Method::PUT, format!("/equipes/{team}/capitaine")),
        (Method::POST, format!("/equipes/{team}/reconduction")),
        (Method::PUT, "/membres/42/steam".to_owned()),
        (Method::PATCH, "/membres/42/steam".to_owned()),
        (Method::DELETE, "/membres/42/steam".to_owned()),
        (Method::PUT, "/membres/42/creneau".to_owned()),
    ];
    // Un corps lisible par toutes les routes (champs inconnus ignorés) : seul le refus compte.
    let body = json!({
        "serverId": "EU-0 1810", "wipeAt": "2099-01-01T00:00:00Z", "text": "x", "name": "Zulu", "role": "titulaire",
        "userId": "42", "cycleId": cycle, "profile": STEAM[0], "hidden": true, "slot": "soir"
    });
    for (method, path) in writes {
        let status = app.write_without_csrf(46, method.clone(), &uri(&path), body.clone()).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "sans CSRF : {method} {path}");
        let (status, _) = app.write(46, method.clone(), &other_uri(&path), body.clone()).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "autre serveur : {method} {path}");
    }
    // Rien n'a changé.
    assert!(app.journal().await.is_empty());
    assert!(steam::link_of(app.db(), &GUILD.to_string(), "42").await.unwrap().is_some());
}

// ---------------------------------------------------------------------------
// Membres

/// Ligne d'un membre dans la liste.
fn row(body: &Value, id: &str) -> Value {
    body["items"].as_array().unwrap().iter().find(|r| r["member"]["id"] == id).unwrap().clone()
}

#[tokio::test]
async fn the_member_list_hides_what_must_be() {
    let app = App::new().await;
    for user in [42, 43, 44] {
        app.link(user).await;
    }
    app.hide(43).await;
    app.playing(42, 30).await;

    let (status, body) = app.get(44, &uri("/membres")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["staff"], false);
    // Tous les membres du clan, pas le visiteur sans rang.
    assert_eq!(body["items"].as_array().unwrap().len(), 5);
    assert_eq!(row(&body, "42")["presence"]["state"], "ingame");
    assert!(row(&body, "42")["playtimeWeek"].as_i64().unwrap() >= 30 * 60);
    assert_eq!((&row(&body, "43")["steam"], &row(&body, "43")["linked"]), (&Value::Null, &Value::Null), "masqué");
    assert_eq!((&row(&body, "45")["linked"], &row(&body, "44")["linked"]), (&Value::Null, &json!(true)));

    let (_, body) = app.get(45, &uri("/membres")).await;
    assert_eq!(body["staff"], true);
    assert_eq!(row(&body, "43")["steam"]["hidden"], true);
    assert_eq!(row(&body, "45")["linked"], false);

    assert_eq!(app.get(47, &uri("/membres")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &other_uri("/membres")).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_member_list_gives_the_last_session_for_the_inactivity_filter() {
    let app = App::new().await;
    for user in [42, 43, 44] {
        app.link(user).await;
    }
    app.playing(42, 30).await;
    app.playing(43, 30).await;
    app.hide(43).await;

    let (_, body) = app.get(44, &uri("/membres")).await;
    let last = row(&body, "42")["lastSessionAt"].as_str().unwrap().to_owned();
    assert!(last.ends_with('Z') && last.starts_with("20"), "{last}");
    // Jamais vu en jeu, ou compte masqué : rien.
    assert_eq!(row(&body, "44")["lastSessionAt"], Value::Null, "{body}");
    assert_eq!(row(&body, "43")["lastSessionAt"], Value::Null, "masqué");
    let (_, body) = app.get(45, &uri("/membres")).await;
    assert!(row(&body, "43")["lastSessionAt"].is_string(), "le staff voit tout");
}

#[tokio::test]
async fn a_member_sheet_is_for_oneself_or_the_staff() {
    let app = App::new().await;
    app.link(42).await;
    app.playing(42, 30).await;
    let cycle = app.cycle("EU-0 1810").await;
    app.team(&cycle, "Alpha", 42, &[]).await;

    let (status, body) = app.get(42, &uri("/membres/42")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!((&body["me"], &body["linked"]), (&json!(true), &json!(true)));
    let days = body["playtimeByDay"].as_array().unwrap();
    assert_eq!(days.len(), 30);
    let recent: i64 = days[28..].iter().map(|d| d["seconds"].as_i64().unwrap()).sum();
    // Une demi-heure, éventuellement à cheval sur minuit (à la seconde près).
    assert!(recent >= 30 * 60 - 2, "{days:?}");
    assert_eq!(body["teams"][0]["name"], "Alpha");
    assert_eq!((&body["teams"][0]["role"], &body["teams"][0]["captain"]), (&json!("titulaire"), &json!(true)));

    assert_eq!(app.get(43, &uri("/membres/42")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(45, &uri("/membres/42")).await.0, StatusCode::OK);
    assert_eq!(app.get(42, &other_uri("/membres/42")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &uri("/membres/abc")).await.0, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn a_member_sheet_shows_the_last_steam_reading() {
    use crate::modules::steam::{api::Owned, playtime};
    let app = App::new().await;
    app.link(42).await;
    app.link(43).await;
    let (status, body) = app.get(42, &uri("/membres/42")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["steamPlaytime"], Value::Null, "pas encore relevé");

    let (gid, at) = (GUILD.to_string(), crate::util::time::utc(2026, 12, 5, 9, 30, 0));
    let played = Owned::Played { total_minutes: 1234, recent_minutes: 56 };
    playtime::record(app.db(), &gid, "42", STEAM[0], played, at).await.unwrap();
    playtime::record(app.db(), &gid, "43", STEAM[1], Owned::Private, at).await.unwrap();
    let (_, body) = app.get(42, &uri("/membres/42")).await;
    assert_eq!(
        body["steamPlaytime"],
        json!({ "totalMinutes": 1234, "recentMinutes": 56, "private": false, "checkedAt": "2026-12-05T09:30:00Z" })
    );
    // Détails de jeu privés : pas de chiffres, l'état « privé » (vu ici par le staff).
    let (_, body) = app.get(45, &uri("/membres/43")).await;
    assert_eq!(body["steamPlaytime"]["private"], true);
    assert_eq!(body["steamPlaytime"]["totalMinutes"], Value::Null);
}

#[tokio::test]
async fn steam_accounts_are_hidden_unlinked_and_linked_by_the_staff() {
    let app = App::new().await;
    app.link(42).await;
    app.link(43).await;

    // Masquer : soi-même seulement.
    let steam = |user: u64| uri(&format!("/membres/{user}/steam"));
    let (status, body) = app.write(42, Method::PATCH, &steam(42), json!({ "hidden": true })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["steam"]["hidden"], true);
    assert_eq!(app.write(46, Method::PATCH, &steam(43), json!({ "hidden": true })).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write(44, Method::PATCH, &steam(44), json!({ "hidden": true })).await.0, StatusCode::NOT_FOUND);
    let show = json!({ "hidden": false });
    assert_eq!(app.write_without_csrf(42, Method::PATCH, &steam(42), show).await, StatusCode::FORBIDDEN);

    // Délier : le sien sans journal ; celui d'un autre, `steam.lier_autrui` (Lead) avec journal.
    assert_eq!(app.write(42, Method::DELETE, &steam(42), json!({})).await.0, StatusCode::NO_CONTENT);
    assert!(app.journal().await.is_empty());
    assert_eq!(app.write(45, Method::DELETE, &steam(43), json!({})).await.0, StatusCode::FORBIDDEN);
    let elsewhere = other_uri("/membres/43/steam");
    assert_eq!(app.write(46, Method::DELETE, &elsewhere, json!({})).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write(46, Method::DELETE, &steam(43), json!({})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(app.write(46, Method::DELETE, &steam(43), json!({})).await.0, StatusCode::NOT_FOUND);
    assert_eq!(app.journal().await, ["steam.unlink"]);

    // Lier en secours pour un autre membre.
    let profile = json!({ "profile": format!("https://steamcommunity.com/profiles/{}/", STEAM[2]) });
    assert_eq!(app.write(42, Method::PUT, &steam(44), profile.clone()).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write(46, Method::PUT, &steam(47), profile.clone()).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let unreadable = json!({ "profile": "pas un profil !" });
    assert_eq!(app.write(46, Method::PUT, &steam(44), unreadable).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, body) = app.write(46, Method::PUT, &steam(44), profile.clone()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!((&body["steam"]["steamId"], &body["steam"]["verified"]), (&json!(STEAM[2]), &json!(false)));
    assert_eq!(app.write(46, Method::PUT, &steam(45), profile).await.0, StatusCode::CONFLICT);
    assert_eq!(app.journal().await, ["steam.link", "steam.unlink"]);
}

#[tokio::test]
async fn a_member_sets_their_usual_slot() {
    let app = App::new().await;
    let slot = |user: u64| uri(&format!("/membres/{user}/creneau"));
    let (status, body) = app.write(42, Method::PUT, &slot(42), json!({ "slot": " 21 h - 1 h " })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["slot"], "21 h - 1 h");
    let long = json!({ "slot": "x".repeat(41) });
    assert_eq!(app.write(42, Method::PUT, &slot(42), long).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(app.write(42, Method::PUT, &slot(43), json!({ "slot": "matin" })).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write(47, Method::PUT, &slot(47), json!({ "slot": "matin" })).await.0, StatusCode::FORBIDDEN);
    let morning = json!({ "slot": "matin" });
    assert_eq!(app.write_without_csrf(42, Method::PUT, &slot(42), morning).await, StatusCode::FORBIDDEN);
    // Celui d'un autre : le staff des équipes, journalisé.
    assert_eq!(app.write(46, Method::PUT, &slot(43), json!({ "slot": "soir" })).await.0, StatusCode::OK);
    assert_eq!(app.journal().await, ["equipe.edit"]);
}

// ---------------------------------------------------------------------------
// Carte de chaleur

#[tokio::test]
async fn the_heatmap_counts_the_clan_hours_without_hidden_accounts() {
    let app = App::new().await;
    for user in [42, 43, 44] {
        app.link(user).await;
        app.playing(user, 20).await;
    }
    app.hide(43).await;

    let (status, body) = app.get(44, &uri("/carte-chaleur")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["days"], 28);
    let cells = body["cells"].as_array().unwrap();
    assert_eq!(cells.len(), 168);
    let total =
        |body: &Value| body["cells"].as_array().unwrap().iter().map(|c| c["seconds"].as_i64().unwrap()).sum::<i64>();
    let players = |body: &Value| body["cells"].as_array().unwrap().iter().map(|c| c["players"].as_i64().unwrap()).max();
    // Un soldat ne compte pas le compte masqué de Bruno ; le staff, si.
    assert_eq!(total(&body), 2 * 20 * 60, "{body}");
    assert_eq!(players(&body), Some(2));
    let (_, body) = app.get(45, &uri("/carte-chaleur?jours=7")).await;
    assert_eq!(body["days"], 7);
    assert_eq!(total(&body), 3 * 20 * 60);

    assert_eq!(app.get(44, &uri("/carte-chaleur?jours=0")).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(app.get(47, &uri("/carte-chaleur")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &other_uri("/carte-chaleur")).await.0, StatusCode::FORBIDDEN);
}
