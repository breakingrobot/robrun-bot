//! Tests des routes de la recherche de mates : droits, garde membre, places,
//! clôture, abonnements, suggestions et journal, sur le routeur complet (voir
//! `tests_lot1`). Sans salon ni catégorie de vocaux réglés : aucun appel à Discord.

use super::{
    tests_lot1::{App, other_uri, uri},
    *,
};
use serde_json::{Value, json};

async fn launch(app: &App, user: u64, body: Value) -> (StatusCode, Value) {
    app.write(user, Method::POST, &uri("/mates/recherches"), body).await
}

/// Recherche de braquage à trois lancée par Elodie (42) ; renvoie son identifiant.
async fn heist(app: &App) -> String {
    let (status, search) = launch(app, 42, json!({ "activity": "braquage", "note": "  banque  " })).await;
    assert_eq!(status, StatusCode::CREATED, "{search}");
    search["id"].as_str().unwrap().to_owned()
}

fn place(id: &str) -> String {
    uri(&format!("/mates/recherches/{id}/place"))
}

fn closing(id: &str) -> String {
    uri(&format!("/mates/recherches/{id}/cloture"))
}

#[tokio::test]
async fn the_mates_board_is_for_the_clan() {
    let app = App::new().await;
    assert_eq!(app.get(47, &uri("/mates")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &other_uri("/mates")).await.0, StatusCode::FORBIDDEN);
    let (status, board) = app.get(42, &uri("/mates")).await;
    assert_eq!(status, StatusCode::OK, "{board}");
    assert_eq!(board["activities"][0], json!({ "code": "braquage", "label": "Braquage", "emoji": "💰", "size": 3 }));
    assert_eq!((board["canManage"].as_bool(), board["subscriptions"].clone()), (Some(false), json!([])));
    assert_eq!((board["active"].clone(), board["suggestions"].clone()), (json!([]), json!([])));
    assert_eq!(board["mySearchId"], Value::Null);
    assert_eq!(app.get(45, &uri("/mates")).await.1["canManage"], true);
}

#[tokio::test]
async fn a_search_fills_up_until_the_group_is_formed_with_the_journal() {
    let app = App::new().await;
    assert_eq!(launch(&app, 42, json!({ "activity": "poker" })).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let too_big = json!({ "activity": "braquage", "size": 4 });
    assert_eq!(launch(&app, 42, too_big).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let body = json!({ "activity": "braquage" });
    assert_eq!(app.write_without_csrf(42, Method::POST, &uri("/mates/recherches"), body).await, StatusCode::FORBIDDEN);

    let (status, search) = launch(&app, 42, json!({ "activity": "braquage", "note": "  banque  " })).await;
    assert_eq!(status, StatusCode::CREATED, "{search}");
    let id = search["id"].as_str().unwrap().to_owned();
    assert_eq!((search["activity"].as_str(), search["size"].as_i64()), (Some("braquage"), Some(3)));
    assert_eq!((search["note"].as_str(), search["status"].as_str()), (Some("banque"), Some("ouverte")));
    assert_eq!(search["host"]["id"], "42");
    assert_eq!((search["mine"].as_bool(), search["canClose"].as_bool()), (Some(true), Some(true)));
    assert_eq!(search["canJoin"], false, "déjà dedans");
    assert!(search["expiresAt"].is_string());
    assert_eq!(search["messageUrl"], Value::Null, "aucun salon réglé");
    // Une seule recherche en cours à la fois.
    let (status, body) = launch(&app, 42, json!({ "activity": "cargo" })).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(app.get(42, &uri("/mates")).await.1["mySearchId"], id);

    let (_, board) = app.get(43, &uri("/mates")).await;
    assert_eq!(
        (board["active"][0]["canJoin"].as_bool(), board["active"][0]["canClose"].as_bool()),
        (Some(true), Some(false))
    );
    let (status, joined) = app.write(43, Method::PUT, &place(&id), json!({})).await;
    assert_eq!(status, StatusCode::OK, "{joined}");
    assert_eq!(joined["members"].as_array().unwrap().len(), 2);
    assert_eq!(app.write(43, Method::PUT, &place(&id), json!({})).await.0, StatusCode::CONFLICT);
    let (status, formed) = app.write(44, Method::PUT, &place(&id), json!({})).await;
    assert_eq!(status, StatusCode::OK, "{formed}");
    assert_eq!((formed["status"].as_str(), formed["filledAt"].is_string()), (Some("complete"), true));
    assert_eq!(formed["members"][2]["id"], "44");
    assert_eq!(app.write(45, Method::PUT, &place(&id), json!({})).await.0, StatusCode::CONFLICT);
    assert_eq!(app.write(45, Method::PUT, &place("inconnue"), json!({})).await.0, StatusCode::NOT_FOUND);
    // Groupe formé : Elodie est libre d'en relancer une.
    assert_eq!(app.get(42, &uri("/mates")).await.1["mySearchId"], Value::Null);
    assert_eq!(app.journal().await, vec!["mates.search"]);
}

#[tokio::test]
async fn members_leave_and_the_host_or_a_lieutenant_closes_with_the_journal() {
    let app = App::new().await;
    let id = heist(&app).await;
    app.write(43, Method::PUT, &place(&id), json!({})).await;
    let (status, left) = app.write(43, Method::DELETE, &place(&id), json!({})).await;
    assert_eq!((status, left["members"].as_array().map(Vec::len)), (StatusCode::OK, Some(1)), "{left}");
    assert_eq!(app.write(43, Method::DELETE, &place(&id), json!({})).await.0, StatusCode::CONFLICT);
    let (status, body) = app.write(42, Method::DELETE, &place(&id), json!({})).await;
    assert_eq!(status, StatusCode::CONFLICT, "le lanceur clôt : {body}");

    assert_eq!(app.write(44, Method::POST, &closing(&id), json!({})).await.0, StatusCode::FORBIDDEN);
    let (status, closed) = app.write(45, Method::POST, &closing(&id), json!({})).await;
    assert_eq!(status, StatusCode::OK, "{closed}");
    assert_eq!((closed["status"].as_str(), closed["closedBy"]["id"].as_str()), (Some("close"), Some("45")));
    assert_eq!(closed["canClose"], false);
    assert_eq!(app.write(42, Method::POST, &closing(&id), json!({})).await.0, StatusCode::CONFLICT);
    assert_eq!(app.write(42, Method::POST, &closing("inconnue"), json!({})).await.0, StatusCode::NOT_FOUND);
    let (_, board) = app.get(42, &uri("/mates")).await;
    assert_eq!((board["active"].clone(), board["history"][0]["id"].as_str()), (json!([]), Some(id.as_str())));
    assert_eq!(app.journal().await, vec!["mates.close", "mates.search"]);
    // Le lanceur clôt lui-même sa nouvelle recherche.
    let again = heist(&app).await;
    assert_eq!(app.write(42, Method::POST, &closing(&again), json!({})).await.0, StatusCode::OK);
}

#[tokio::test]
async fn an_admin_outside_the_clan_acts_in_nobody_s_name() {
    let app = App::new().await;
    let id = heist(&app).await;
    app.grant_manage_guild(47);
    let (status, board) = app.get(47, &uri("/mates")).await;
    assert_eq!((status, board["canManage"].as_bool()), (StatusCode::OK, Some(true)), "{board}");
    assert_eq!(board["active"][0]["canClose"], false, "rien en son nom, même avec `mates.gerer`");
    assert_eq!(launch(&app, 47, json!({ "activity": "cargo" })).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(app.write(47, Method::PUT, &place(&id), json!({})).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(app.write(47, Method::POST, &closing(&id), json!({})).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let subs = json!({ "activities": ["cargo"] });
    assert_eq!(app.write(47, Method::PUT, &uri("/mates/abonnements"), subs).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(app.journal().await, vec!["mates.search"]);
}

#[tokio::test]
async fn subscriptions_are_chosen_activity_by_activity() {
    let app = App::new().await;
    let path = uri("/mates/abonnements");
    let (status, body) = app.write(42, Method::PUT, &path, json!({ "activities": ["raid", "cargo", "raid"] })).await;
    assert_eq!((status, body), (StatusCode::OK, json!({ "activities": ["cargo", "raid"] })));
    assert_eq!(app.get(42, &uri("/mates")).await.1["subscriptions"], json!(["cargo", "raid"]));
    assert_eq!(app.get(43, &uri("/mates")).await.1["subscriptions"], json!([]));
    let unknown = json!({ "activities": ["poker"] });
    assert_eq!(app.write(42, Method::PUT, &path, unknown).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, body) = app.write(42, Method::PUT, &path, json!({ "activities": [] })).await;
    assert_eq!((status, body), (StatusCode::OK, json!({ "activities": [] })));
    assert_eq!(
        app.write(42, Method::PUT, &other_uri("/mates/abonnements"), json!({ "activities": [] })).await.0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn players_in_game_without_their_team_are_suggested() {
    let app = App::new().await;
    let cycle = app.cycle("EU-0 1810").await;
    app.team(&cycle, "Alpha", 42, &[43]).await;
    for user in [42, 43, 44, 45, 46] {
        app.link(user).await;
    }
    // Alpha joue à deux ; Chloé (44) joue sans équipe ; Lina (45) aussi, mais son compte est masqué.
    for user in [42, 43, 44, 45] {
        app.playing(user, 10).await;
    }
    app.hide(45).await;
    let ids = |board: &Value| -> Vec<String> {
        board["suggestions"].as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap().to_owned()).collect()
    };
    assert_eq!(ids(&app.get(46, &uri("/mates")).await.1), ["44"]);
    assert!(ids(&app.get(44, &uri("/mates")).await.1).is_empty(), "pas soi-même");
    // Chloé lance une recherche : elle n'est plus seule.
    launch(&app, 44, json!({ "activity": "ville" })).await;
    assert!(ids(&app.get(46, &uri("/mates")).await.1).is_empty());
}

/// Chaque écriture refuse une requête sans en-têtes CSRF et une requête sur un autre serveur Discord.
#[tokio::test]
async fn every_mates_write_needs_csrf_and_the_right_guild() {
    let app = App::new().await;
    let id = heist(&app).await;
    let writes = [
        (Method::POST, "/mates/recherches".to_owned()),
        (Method::PUT, format!("/mates/recherches/{id}/place")),
        (Method::DELETE, format!("/mates/recherches/{id}/place")),
        (Method::POST, format!("/mates/recherches/{id}/cloture")),
        (Method::PUT, "/mates/abonnements".to_owned()),
    ];
    let body = json!({ "activity": "cargo", "activities": ["cargo"] });
    for (method, path) in writes {
        let status = app.write_without_csrf(45, method.clone(), &uri(&path), body.clone()).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "sans CSRF : {method} {path}");
        let (status, _) = app.write(45, method.clone(), &other_uri(&path), body.clone()).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "autre serveur : {method} {path}");
    }
    // Rien n'a changé.
    assert_eq!(app.journal().await, vec!["mates.search"]);
    assert_eq!(app.get(45, &uri("/mates")).await.1["subscriptions"], json!([]));
}

#[tokio::test]
async fn a_member_launches_three_searches_an_hour_at_most() {
    let app = App::new().await;
    for _ in 0..3 {
        let id = heist(&app).await;
        assert_eq!(app.write(42, Method::POST, &closing(&id), json!({})).await.0, StatusCode::OK);
    }
    let (status, body) = launch(&app, 42, json!({ "activity": "cargo" })).await;
    let error = body["error"].as_str().unwrap_or_default();
    assert_eq!(
        (status, error.contains("<t:"), error.contains("possible à ")),
        (StatusCode::CONFLICT, false, true),
        "{body}"
    );
}
