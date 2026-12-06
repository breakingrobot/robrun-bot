//! Tests des réglages de l'accueil : réservés à `accueil.regler` (« Gérer le
//! serveur » par défaut), journalisés, bornés au serveur, salons vérifiés dans
//! le cache (voir `tests_lot1`). Aucun message n'est envoyé à Discord.

use super::{
    tests_lot1::{App, GUILD, OTHER_GUILD, other_uri, uri},
    *,
};
use serde_json::{Value, json};

const PATH: &str = "/config/accueil";

/// Salon textuel (0), d'annonces (5) ou vocal (2) posé dans le cache, sur `guild`.
fn channel(app: &App, guild: u64, id: u64, name: &str, kind: u8) {
    let channel = json!({
        "id": id.to_string(), "type": kind, "guild_id": guild.to_string(), "name": name, "position": id,
        "permission_overwrites": []
    });
    let event = twilight_model::gateway::payload::incoming::ChannelCreate(serde_json::from_value(channel).unwrap());
    app.ctx.cache.update(&event);
}

/// Serveur des tests avec ses salons ; un salon d'un autre serveur et un vocal, jamais proposés.
async fn app() -> App {
    let app = App::new().await;
    channel(&app, GUILD, 501, "bienvenue", 0);
    channel(&app, GUILD, 502, "reglement", 0);
    channel(&app, GUILD, 503, "annonces", 5);
    channel(&app, GUILD, 504, "general", 0);
    channel(&app, GUILD, 505, "Vocal", 2);
    channel(&app, OTHER_GUILD, 601, "ailleurs", 0);
    app
}

fn update() -> Value {
    json!({
        "channelId": "501",
        "text": "  Bienvenue chez nous !  ",
        "imageUrl": "https://cdn.discordapp.com/attachments/1/2/banniere.png",
        "rulesChannelId": "502",
        "applyChannelId": "",
        "generalChannelId": "504",
        "leaveChannelId": "",
        "leaveEnabled": true
    })
}

#[tokio::test]
async fn the_welcome_settings_are_for_server_managers_only() {
    let app = app().await;
    for user in [42, 45, 46, 47] {
        assert_eq!(app.get(user, &uri(PATH)).await.0, StatusCode::FORBIDDEN, "{user} sans « Gérer le serveur »");
        assert_eq!(app.write(user, Method::PUT, &uri(PATH), update()).await.0, StatusCode::FORBIDDEN);
    }
    app.grant_manage_guild(46);
    let (status, body) = app.get(46, &uri(PATH)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["channelId"], "", "jamais réglé : pas de message de bienvenue");
    assert_eq!(body["leaveEnabled"], true, "départs actifs par défaut");
    assert_eq!(body["text"], "");
    assert_eq!(body["defaultText"], crate::modules::accueil::DEFAULT_TEXT);
    assert_eq!((body["guildName"].as_str(), body["memberCount"].as_u64()), (Some("Clan"), Some(6)));
    assert_eq!(body["updatedAt"], Value::Null);
    // Salons textuels et d'annonces du serveur seulement, dans l'ordre du serveur.
    assert_eq!(
        body["channels"],
        json!([
            { "id": "501", "name": "bienvenue" },
            { "id": "502", "name": "reglement" },
            { "id": "503", "name": "annonces" },
            { "id": "504", "name": "general" }
        ])
    );
    assert_eq!(app.get(46, &other_uri(PATH)).await.0, StatusCode::FORBIDDEN, "autre serveur");
}

#[tokio::test]
async fn saving_the_welcome_replaces_the_settings_and_is_journaled() {
    let app = app().await;
    app.grant_manage_guild(46);
    let (status, saved) = app.write(46, Method::PUT, &uri(PATH), update()).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["text"], "Bienvenue chez nous !");
    assert_eq!((saved["channelId"].as_str(), saved["generalChannelId"].as_str()), (Some("501"), Some("504")));
    assert!(saved["updatedAt"].is_string());
    assert_eq!(app.get(46, &uri(PATH)).await.1, saved);
    assert_eq!(app.journal().await, ["config"]);
    let stored = crate::modules::accueil::service::get(app.db(), &GUILD.to_string()).await.unwrap();
    assert_eq!(stored.rules_channel_id.as_deref(), Some("502"));
    let other = crate::modules::accueil::service::get(app.db(), &OTHER_GUILD.to_string()).await.unwrap();
    assert_eq!(other.channel_id, None, "borné au serveur");

    // Tout est remplacé : salons vidés, départs coupés.
    let quiet = json!({
        "channelId": "", "text": "", "imageUrl": "", "rulesChannelId": "", "applyChannelId": "",
        "generalChannelId": "", "leaveChannelId": "", "leaveEnabled": false
    });
    let (status, saved) = app.write(46, Method::PUT, &uri(PATH), quiet).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!((saved["channelId"].as_str(), saved["leaveEnabled"].as_bool()), (Some(""), Some(false)));
}

#[tokio::test]
async fn saving_says_which_rights_the_bot_lacks_without_refusing() {
    let app = app().await;
    app.grant_manage_guild(46);
    // Le rôle du bot voit les salons, sans plus.
    app.add_bot(820, "1024");
    let (status, saved) = app.write(46, Method::PUT, &uri(PATH), update()).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(
        saved["postProblems"],
        json!(["Le bot ne peut pas publier le message de bienvenue dans #bienvenue : il lui manque « Envoyer des \
             messages » et « Intégrer des liens ». Donnez ces droits à son rôle dans le salon ou sa catégorie."]),
        "départs dans le même salon : un seul constat"
    );
    assert_eq!(app.journal().await, ["config"], "enregistré quand même");
    assert_eq!(app.get(46, &uri(PATH)).await.1["postProblems"], saved["postProblems"]);
}

#[tokio::test]
async fn a_server_manager_outside_the_clan_may_set_the_welcome() {
    // Les réglages ne sont enregistrés au nom de personne : pas de garde membre, comme `/config`.
    let app = app().await;
    app.grant_manage_guild(47);
    let (status, body) = app.write(47, Method::PUT, &uri(PATH), update()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn foreign_channels_and_bad_input_are_refused() {
    let app = app().await;
    app.grant_manage_guild(46);
    // Le message nomme le champ fautif (un salon supprimé depuis, par exemple).
    for (key, value, field) in [
        ("channelId", "601", "Salon de bienvenue"),
        ("rulesChannelId", "505", "Salon du règlement"),
        ("leaveChannelId", "999", "Salon des départs"),
    ] {
        let mut body = update();
        body[key] = json!(value);
        let (status, error) = app.write(46, Method::PUT, &uri(PATH), body).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{key} : {error}");
        assert!(error["error"].as_str().unwrap().starts_with(&format!("{field} introuvable")), "{error}");
    }
    let mut body = update();
    body["imageUrl"] = json!("http://exemple.fr/a.png");
    let (status, error) = app.write(46, Method::PUT, &uri(PATH), body).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(error["error"].as_str().unwrap().contains("https"), "{error}");
    assert_eq!(app.write_without_csrf(46, Method::PUT, &uri(PATH), update()).await, StatusCode::FORBIDDEN);
    assert!(app.journal().await.is_empty(), "rien d'enregistré");
}
