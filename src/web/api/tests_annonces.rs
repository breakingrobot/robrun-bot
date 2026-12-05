//! Tests des routes des annonces : droits, garde membre, journal et bornage au
//! serveur, sur le routeur complet (voir `tests_lot1`). Les annonces sont
//! posées en base : aucun appel à Steam ni à Discord.

use super::{
    tests_lot1::{App, GUILD, OTHER_GUILD, other_uri, uri},
    *,
};
use crate::modules::annonces::{service, source::Item};
use serde_json::{Value, json};

fn item(gid: &str, title: &str, published_at: DbTime) -> Item {
    Item {
        gid: gid.to_owned(),
        title: title.to_owned(),
        url: format!("https://store.steampowered.com/news/app/4262460/view/{gid}"),
        author: "Kefir".to_owned(),
        contents: "[h2]Fixes[/h2][list][*][b]Crash[/b] corrigé[/list]".to_owned(),
        published_at,
    }
}

/// Deux annonces sur le serveur des tests (une récente, une ancienne), une sur l'autre serveur.
async fn seed(app: &App) -> (String, String) {
    let now = DbTime::now();
    let old = DbTime(now.0 - jiff::SignedDuration::from_hours(24 * 30));
    let items = [item("2", "Patch 0.3.2", now), item("1", "Early Access", old)];
    service::record(app.db(), &GUILD.to_string(), &items, now, now).await.unwrap();
    service::record(app.db(), &OTHER_GUILD.to_string(), &items[..1], now, now).await.unwrap();
    let mine = service::list(app.db(), &GUILD.to_string(), 1).await.unwrap()[0].id.clone();
    let other = service::list(app.db(), &OTHER_GUILD.to_string(), 1).await.unwrap()[0].id.clone();
    (mine, other)
}

async fn summarize(app: &App, user: u64, id: &str, summary: &str) -> (StatusCode, Value) {
    app.write(user, Method::PUT, &uri(&format!("/annonces/{id}/resume")), json!({ "summary": summary })).await
}

#[tokio::test]
async fn the_announcements_are_for_the_clan() {
    let app = App::new().await;
    assert_eq!(app.get(47, &uri("/annonces")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &other_uri("/annonces")).await.0, StatusCode::FORBIDDEN);
    let (status, board) = app.get(42, &uri("/annonces")).await;
    assert_eq!(status, StatusCode::OK, "{board}");
    let empty = json!({
        "items": [], "canManage": false, "channelConfigured": false,
        "canPublish": false, "publishChannels": [], "mentionRoles": [], "staffItems": []
    });
    assert_eq!(board, empty);

    seed(&app).await;
    let (_, board) = app.get(42, &uri("/annonces")).await;
    let items = board["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "rien de l'autre serveur : {board}");
    let latest = &items[0];
    assert_eq!((latest["title"].as_str(), latest["status"].as_str()), (Some("Patch 0.3.2"), Some("a_publier")));
    assert_eq!(items[1]["status"], "historique");
    assert_eq!(latest["messageUrl"], Value::Null);
    let html = latest["bodyHtml"].as_str().unwrap();
    assert!(html.contains("<strong>Crash</strong>"), "{html}");
    assert_eq!(app.get(46, &uri("/annonces")).await.1["canManage"], true, "un Lead résume");
    assert_eq!(app.get(45, &uri("/annonces")).await.1["canManage"], false, "un Lieutenant, non");
}

#[tokio::test]
async fn a_lead_writes_and_removes_a_summary_with_the_journal() {
    let app = App::new().await;
    let (id, other) = seed(&app).await;
    assert_eq!(summarize(&app, 45, &id, "Résumé").await.0, StatusCode::FORBIDDEN);
    let path = uri(&format!("/annonces/{id}/resume"));
    let body = json!({ "summary": "Résumé" });
    assert_eq!(app.write_without_csrf(46, Method::PUT, &path, body).await, StatusCode::FORBIDDEN);
    assert_eq!(summarize(&app, 46, &"x".repeat(1001), "Résumé").await.0, StatusCode::NOT_FOUND);
    assert_eq!(summarize(&app, 46, &id, &"x".repeat(1001)).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    // L'annonce d'un autre serveur n'existe pas ici.
    assert_eq!(summarize(&app, 46, &other, "Résumé").await.0, StatusCode::NOT_FOUND);

    let (status, saved) = summarize(&app, 46, &id, "  Raids rééquilibrés, tourelles corrigées.  ").await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["summary"], "Raids rééquilibrés, tourelles corrigées.");
    assert_eq!(saved["summaryBy"]["id"], "46");
    assert!(saved["summaryAt"].is_string());
    let (status, cleared) = summarize(&app, 46, &id, "   ").await;
    assert_eq!((status, &cleared["summary"], &cleared["summaryBy"]), (StatusCode::OK, &Value::Null, &Value::Null));
    assert_eq!(app.journal().await, vec!["annonces.resume", "annonces.resume"]);
    let untouched = service::get(app.db(), &OTHER_GUILD.to_string(), &other).await.unwrap().unwrap();
    assert_eq!(untouched.summary, None);
}

#[tokio::test]
async fn an_admin_outside_the_clan_writes_no_summary_in_their_name() {
    let app = App::new().await;
    let (id, _) = seed(&app).await;
    app.grant_manage_guild(47);
    let (status, board) = app.get(47, &uri("/annonces")).await;
    assert_eq!((status, board["canManage"].as_bool()), (StatusCode::OK, Some(false)), "{board}");
    assert_eq!(summarize(&app, 47, &id, "Résumé").await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(app.journal().await.is_empty());
}

// --- Annonces du staff -------------------------------------------------------

/// Salon des annonces du staff ; 501 : le bot n'y écrit pas ; 600 : sur l'autre serveur.
const CHANNEL: u64 = 500;
const MUTED: u64 = 501;
const ELSEWHERE: u64 = 600;
/// Rôle du bot : voir, écrire, intégrer des liens (sans mentionner @everyone).
const BOT_ROLE: u64 = 800;

/// Pose un salon textuel dans le cache ; `deny_bot` : le bot ne peut pas y écrire.
fn add_channel(app: &App, id: u64, guild: u64, name: &str, deny_bot: bool) {
    use twilight_model::gateway::payload::incoming::ChannelCreate;
    let overwrites = if deny_bot {
        json!([{ "id": BOT_ROLE.to_string(), "type": 0, "allow": "0", "deny": "2048" }])
    } else {
        json!([])
    };
    let channel = json!({
        "id": id.to_string(), "type": 0, "guild_id": guild.to_string(), "name": name, "position": id,
        "permission_overwrites": overwrites
    });
    app.ctx.cache.update(&ChannelCreate(serde_json::from_value(channel).unwrap()));
}

/// Rôle du bot avec, en plus, « Mentionner @everyone, @here et tous les rôles ».
const BOT_PINGS: &str = "150528";

/// Pose le bot (utilisateur 2) sur le serveur, avec son rôle.
fn add_bot(app: &App) {
    add_bot_with(app, "19456");
}

/// Pose un salon que seul le bot voit (les membres, Lead compris, n'y ont pas accès).
fn add_private_channel(app: &App, id: u64) {
    use twilight_model::gateway::payload::incoming::ChannelCreate;
    let channel = json!({
        "id": id.to_string(), "type": 0, "guild_id": GUILD.to_string(), "name": "staff-prive", "position": id,
        "permission_overwrites": [
            { "id": GUILD.to_string(), "type": 0, "allow": "0", "deny": "1024" },
            { "id": BOT_ROLE.to_string(), "type": 0, "allow": "1024", "deny": "0" }
        ]
    });
    app.ctx.cache.update(&ChannelCreate(serde_json::from_value(channel).unwrap()));
}

/// Pose un rôle du serveur.
fn add_role(app: &App, id: u64, name: &str, managed: bool, mentionable: bool) {
    use twilight_model::gateway::payload::incoming::RoleCreate;
    let role = json!({
        "id": id.to_string(), "name": name, "color": 0, "hoist": false, "managed": managed,
        "mentionable": mentionable, "permissions": "0", "position": 2, "flags": 0,
        "colors": { "primary_color": 0, "secondary_color": null, "tertiary_color": null }
    });
    app.ctx.cache.update(&RoleCreate { guild_id: Id::new(GUILD), role: serde_json::from_value(role).unwrap() });
}

fn add_bot_with(app: &App, permissions: &str) {
    use twilight_model::gateway::payload::incoming::{MemberAdd, RoleCreate};
    let role = json!({
        "id": BOT_ROLE.to_string(), "name": "Bot", "color": 0, "hoist": false, "managed": true, "mentionable": false,
        "permissions": permissions, "position": 5, "flags": 0,
        "colors": { "primary_color": 0, "secondary_color": null, "tertiary_color": null }
    });
    app.ctx.cache.update(&RoleCreate { guild_id: Id::new(GUILD), role: serde_json::from_value(role).unwrap() });
    let member = json!({
        "guild_id": GUILD.to_string(),
        "user": { "id": "2", "username": "bot", "global_name": null, "avatar": null, "discriminator": "0", "bot": true },
        "roles": [BOT_ROLE.to_string()], "joined_at": "2026-01-01T00:00:00.000000+00:00",
        "deaf": false, "mute": false, "flags": 0
    });
    app.ctx.cache.update(&serde_json::from_value::<MemberAdd>(member).unwrap());
}

fn announcement(channel: u64) -> Value {
    json!({
        "channelId": channel.to_string(), "title": "Op ce soir", "text": "Rendez-vous **21 h**.",
        "color": "orange", "imageUrl": "", "mention": "aucune", "roleId": null
    })
}

async fn publish(app: &App, user: u64, body: Value) -> (StatusCode, Value) {
    app.write(user, Method::POST, &uri("/annonces/publier"), body).await
}

#[tokio::test]
async fn a_lead_sees_the_channels_where_the_bot_can_publish() {
    let app = App::new().await;
    add_bot(&app);
    add_channel(&app, CHANNEL, GUILD, "annonces", false);
    add_channel(&app, MUTED, GUILD, "lecture-seule", true);
    let (_, board) = app.get(42, &uri("/annonces")).await;
    assert_eq!((&board["canPublish"], &board["publishChannels"]), (&json!(false), &json!([])), "un Soldat, non");
    assert_eq!(board["mentionRoles"], json!([]));
    let (status, board) = app.get(46, &uri("/annonces")).await;
    assert_eq!(status, StatusCode::OK, "{board}");
    assert_eq!(board["canPublish"], true);
    assert_eq!(board["publishChannels"], json!([{ "id": CHANNEL.to_string(), "name": "annonces" }]));
    // Seuls les rôles mentionnables, hors rôles gérés par une intégration (le rôle du bot, par exemple).
    add_role(&app, 700, "Raid", false, true);
    add_role(&app, 701, "Intégration", true, true);
    let (_, board) = app.get(46, &uri("/annonces")).await;
    let roles: Vec<&str> =
        board["mentionRoles"].as_array().unwrap().iter().filter_map(|r| r["name"].as_str()).collect();
    assert_eq!(roles, ["Raid"]);
}

#[tokio::test]
async fn the_author_must_see_the_channel_and_may_only_ping_with_the_right() {
    const PRIVATE: u64 = 502;
    let app = App::new().await;
    add_bot_with(&app, BOT_PINGS);
    add_channel(&app, CHANNEL, GUILD, "annonces", false);
    add_private_channel(&app, PRIVATE);
    let (_, board) = app.get(46, &uri("/annonces")).await;
    assert_eq!(board["publishChannels"], json!([{ "id": CHANNEL.to_string(), "name": "annonces" }]), "{board}");

    let with = |patch: Value| {
        let mut body = announcement(CHANNEL);
        for (key, value) in patch.as_object().unwrap() {
            body[key] = value.clone();
        }
        body
    };
    // Le bot peut pinguer, le Lead non : il ne pingue pas tout le serveur par le bot.
    for (patch, expected) in [
        (json!({ "mention": "everyone" }), "Tu n'as pas le droit de mentionner @everyone"),
        (json!({ "mention": "here" }), "Tu n'as pas le droit de mentionner @everyone"),
        (json!({ "mention": "role", "roleId": "300" }), "Tu n'as pas le droit de mentionner ce rôle"),
        // Salon forgé que le Lead ne voit pas : rien n'en est révélé.
        (json!({ "channelId": PRIVATE.to_string() }), "Salon introuvable"),
    ] {
        let (status, body) = publish(&app, 46, with(patch.clone())).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{patch} : {body}");
        assert!(body["error"].as_str().unwrap().contains(expected), "{patch} : {body}");
    }
    assert!(app.journal().await.is_empty());
}

#[tokio::test]
async fn once_sent_a_failed_history_does_not_turn_into_a_failure() {
    use crate::modules::annonces::staff::{Draft, Mention, publish};
    let app = App::new().await;
    sqlx::query(r#"DROP TABLE "AnnonceStaff""#).execute(app.db()).await.unwrap();
    let draft = Draft::parse("Op ce soir", "21 h", "", "", Mention::None).unwrap();
    let mut live = app.ctx.events.subscribe();
    let saved = publish::finish(&app.ctx, Id::new(GUILD), "500", "900", &draft, "46").await;
    assert_eq!(saved.message_url(), format!("https://discord.com/channels/{GUILD}/500/900"));
    assert_eq!(saved.title, "Op ce soir");
    assert!(live.try_recv().is_ok(), "le site est prévenu quand même");
}

#[tokio::test]
async fn publishing_needs_the_right_the_clan_and_a_channel_the_bot_can_write_in() {
    let app = App::new().await;
    add_bot(&app);
    add_channel(&app, CHANNEL, GUILD, "annonces", false);
    add_channel(&app, MUTED, GUILD, "lecture-seule", true);
    add_channel(&app, ELSEWHERE, OTHER_GUILD, "ailleurs", false);
    assert_eq!(publish(&app, 45, announcement(CHANNEL)).await.0, StatusCode::FORBIDDEN, "un Lieutenant, non");
    let path = uri("/annonces/publier");
    assert_eq!(app.write_without_csrf(46, Method::POST, &path, announcement(CHANNEL)).await, StatusCode::FORBIDDEN);
    app.grant_manage_guild(47);
    assert_eq!(
        publish(&app, 47, announcement(CHANNEL)).await.0,
        StatusCode::UNPROCESSABLE_ENTITY,
        "admin hors du clan"
    );

    let refused = |patch: Value| {
        let mut body = announcement(CHANNEL);
        for (key, value) in patch.as_object().unwrap() {
            body[key] = value.clone();
        }
        body
    };
    for (patch, expected) in [
        (json!({ "title": "  " }), "Le titre est obligatoire."),
        (json!({ "text": "x".repeat(4001) }), "4000 caractères"),
        (json!({ "color": "fuchsia" }), "Couleur inconnue"),
        (json!({ "imageUrl": "http://exemple.fr/a.png" }), "https://"),
        (json!({ "mention": "tous" }), "Mention inconnue"),
        (json!({ "mention": "everyone" }), "@everyone"),
        (json!({ "mention": "role", "roleId": "300" }), "mentionnable"),
        (json!({ "channelId": MUTED.to_string() }), "Envoyer des messages"),
        (json!({ "channelId": ELSEWHERE.to_string() }), "Salon introuvable"),
        (json!({ "channelId": "999" }), "Salon introuvable"),
    ] {
        let (status, body) = publish(&app, 46, refused(patch.clone())).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{patch} : {body}");
        assert!(body["error"].as_str().unwrap().contains(expected), "{patch} : {body}");
    }
    assert!(app.journal().await.is_empty());
}

#[tokio::test]
async fn the_staff_history_shows_what_the_viewer_can_see() {
    use crate::modules::annonces::staff::{
        Draft, Mention,
        service::{self as staff, Posted, StaffAnnonce},
    };
    let app = App::new().await;
    add_channel(&app, CHANNEL, GUILD, "annonces", false);
    let draft = Draft::parse("Op ce soir", "Rendez-vous **21 h**.", "orange", "", Mention::Here).unwrap();
    let posted = |channel: &'static str, message: &'static str| Posted {
        channel_id: channel,
        message_id: message,
        author_id: "46",
        at: DbTime::now(),
    };
    staff::insert(app.db(), &StaffAnnonce::new(&GUILD.to_string(), &draft, &posted("500", "900"))).await.unwrap();
    // Salon inconnu du bot (supprimé, ou que personne ne voit) : pas affichée.
    staff::insert(app.db(), &StaffAnnonce::new(&GUILD.to_string(), &draft, &posted("502", "901"))).await.unwrap();
    staff::insert(app.db(), &StaffAnnonce::new(&OTHER_GUILD.to_string(), &draft, &posted("600", "902"))).await.unwrap();

    let (status, board) = app.get(42, &uri("/annonces")).await;
    assert_eq!(status, StatusCode::OK, "{board}");
    let items = board["staffItems"].as_array().unwrap();
    assert_eq!(items.len(), 1, "{board}");
    let item = &items[0];
    assert_eq!((item["title"].as_str(), item["channelName"].as_str()), (Some("Op ce soir"), Some("annonces")));
    assert_eq!(item["bodyHtml"].as_str().unwrap(), "<p>Rendez-vous <strong>21 h</strong>.</p>");
    assert_eq!((item["color"].as_u64(), item["mention"].as_str()), (Some(0xe6_7e_22), Some("@here")));
    assert_eq!(item["author"]["id"], "46");
    assert_eq!(item["messageUrl"], format!("https://discord.com/channels/{GUILD}/500/900"));
}
