//! Tests de la page publique : lecture sans connexion, 404 tant qu'elle est
//! désactivée, aucune donnée sensible, réglages réservés aux admins du clan et
//! journalisés, bornés au serveur (voir `tests_lot1`).

use super::{
    tests_lot1::{App, GUILD, OTHER_GUILD, other_uri, uri},
    *,
};
use axum::body::Body;
use serde_json::{Value, json};

fn public_uri(guild: u64) -> String {
    format!("/api/public/{guild}")
}

/// Lecture sans cookie de session.
async fn anonymous(app: &App, path: &str) -> (StatusCode, Value) {
    app.send(axum::http::Request::get(path).body(Body::empty()).unwrap()).await
}

fn page(enabled: bool) -> Value {
    json!({
        "enabled": enabled,
        "name": "  Les Robots ",
        "logoUrl": "",
        "text": "Clan francophone, on recrute.",
        "showHeadcount": true,
        "applyUrl": "https://discord.gg/robots"
    })
}

#[tokio::test]
async fn the_public_page_is_hidden_until_an_admin_enables_it() {
    let app = App::new().await;
    let (status, body) = anonymous(&app, &public_uri(GUILD)).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert!(body["error"].is_string());
    app.grant_manage_guild(46);

    // Rédigée sans être activée : toujours introuvable.
    let (status, saved) = app.write(46, Method::PUT, &uri("/page-publique"), page(false)).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(anonymous(&app, &public_uri(GUILD)).await.0, StatusCode::NOT_FOUND);

    assert_eq!(app.write(46, Method::PUT, &uri("/page-publique"), page(true)).await.0, StatusCode::OK);
    let (status, public) = anonymous(&app, &public_uri(GUILD)).await;
    assert_eq!(status, StatusCode::OK, "{public}");
    // Effectif : Elodie, Bruno, Chloé, Lina et Marc ; pas le visiteur sans rang.
    assert_eq!(
        public,
        json!({
            "name": "Les Robots",
            "logoUrl": null,
            "text": "Clan francophone, on recrute.",
            "headcount": 5,
            "applyUrl": "https://discord.gg/robots"
        })
    );

    // Désactivée de nouveau : 404, comme un serveur inconnu ou hors du bot.
    assert_eq!(app.write(46, Method::PUT, &uri("/page-publique"), page(false)).await.0, StatusCode::OK);
    assert_eq!(anonymous(&app, &public_uri(GUILD)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(anonymous(&app, &public_uri(OTHER_GUILD)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(anonymous(&app, "/api/public/abc").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_public_page_shows_nothing_sensitive() {
    let app = App::new().await;
    // Données du clan : cycle (serveur de jeu), équipe, base d'équipe.
    let cycle = app.cycle("EU-0 1810").await;
    let team = app.team(&cycle, "Alpha", 42, &[43]).await;
    let spot = json!({ "district": "Fall Rock T2", "colony": 12 });
    assert_eq!(app.write(42, Method::PUT, &uri(&format!("/raid/bases/{team}")), spot).await.0, StatusCode::OK);
    app.grant_manage_guild(46);
    let mut hidden = page(true);
    hidden["showHeadcount"] = json!(false);
    hidden["name"] = json!("");
    assert_eq!(app.write(46, Method::PUT, &uri("/page-publique"), hidden).await.0, StatusCode::OK);

    let (status, public) = anonymous(&app, &public_uri(GUILD)).await;
    assert_eq!(status, StatusCode::OK, "{public}");
    // Liste blanche : ces cinq champs, rien d'autre ; nom du serveur par défaut, effectif masqué.
    let keys: Vec<&str> = public.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, vec!["applyUrl", "headcount", "logoUrl", "name", "text"]);
    assert_eq!((public["name"].as_str(), &public["headcount"]), (Some("Clan"), &Value::Null));
    let raw = public.to_string();
    for secret in ["EU-0 1810", "Burning Peak", "Alpha", "Fall Rock", "42", "43", "46", "Elodie", "Marc", &team, &cycle]
    {
        assert!(!raw.contains(secret), "« {secret} » ne doit pas paraître : {raw}");
    }
}

#[tokio::test]
async fn only_admins_of_the_clan_edit_the_page_with_the_journal() {
    let app = App::new().await;
    // Lead sans « Gérer le serveur », visiteur, autre serveur : refusés.
    assert_eq!(app.get(46, &uri("/page-publique")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write(46, Method::PUT, &uri("/page-publique"), page(true)).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(47, &uri("/page-publique")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(anonymous(&app, &uri("/page-publique")).await.0, StatusCode::UNAUTHORIZED);
    app.grant_manage_guild(46);
    assert_eq!(app.get(46, &other_uri("/page-publique")).await.0, StatusCode::FORBIDDEN);

    // Jamais réglée : désactivée, effectif proposé, valeurs du serveur.
    let (status, settings) = app.get(46, &uri("/page-publique")).await;
    assert_eq!(status, StatusCode::OK, "{settings}");
    assert_eq!((settings["enabled"].as_bool(), settings["showHeadcount"].as_bool()), (Some(false), Some(true)));
    assert_eq!((settings["guildName"].as_str(), settings["headcount"].as_i64()), (Some("Clan"), Some(5)));
    assert_eq!(settings["publicPath"], format!("/clan/{GUILD}"));
    assert_eq!(settings["updatedBy"], Value::Null);

    // Saisie refusée, écriture sans en-tête CSRF : rien n'est enregistré.
    let mut wrong = page(true);
    wrong["logoUrl"] = json!("https://exemple.fr/logo.png");
    let (status, body) = app.write(46, Method::PUT, &uri("/page-publique"), wrong).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["error"].as_str().unwrap().contains("Discord"), "{body}");
    assert_eq!(
        app.write_without_csrf(46, Method::PUT, &uri("/page-publique"), page(true)).await,
        StatusCode::FORBIDDEN
    );
    assert!(app.journal().await.is_empty());

    let (status, saved) = app.write(46, Method::PUT, &uri("/page-publique"), page(true)).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!((saved["enabled"].as_bool(), saved["name"].as_str()), (Some(true), Some("Les Robots")));
    assert_eq!(saved["updatedBy"]["id"], "46");
    assert_eq!(app.journal().await, vec!["page.publique"]);
    // Bornée au serveur : l'autre serveur n'a pas de page.
    assert_eq!(crate::modules::page_publique::service::get(app.db(), &OTHER_GUILD.to_string()).await.unwrap(), None);
}

#[tokio::test]
async fn an_admin_outside_the_clan_publishes_nothing() {
    let app = App::new().await;
    app.grant_manage_guild(47);
    assert_eq!(app.get(47, &uri("/page-publique")).await.0, StatusCode::OK);
    let (status, body) = app.write(47, Method::PUT, &uri("/page-publique"), page(true)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(anonymous(&app, &public_uri(GUILD)).await.0, StatusCode::NOT_FOUND);
    assert!(app.journal().await.is_empty());
}
