//! Tests des routes de l'alerte raid : droits, garde membre, titulaires,
//! anti-abus, « J'arrive », clôture et journal, sur le routeur complet (voir
//! `tests_lot1`). Sans salon ni catégorie réglés : aucun appel à Discord.

use super::{
    tests_lot1::{App, GUILD, other_uri, uri},
    *,
};
use crate::modules::raid::config as raid_config;
use serde_json::{Value, json};

/// Cycle en cours, équipe « Alpha » d'Elodie (42) et Bruno (43) ; Chloé (44) hors équipe.
async fn alpha(app: &App) -> String {
    let cycle = app.cycle("EU-0 1810").await;
    app.team(&cycle, "Alpha", 42, &[43]).await
}

/// Base d'Alpha déclarée par Elodie ; renvoie son identifiant.
async fn base(app: &App, team: &str) -> String {
    let body = json!({ "district": "Fall Rock T2", "colony": 12 });
    let (status, base) = app.write(42, Method::PUT, &uri(&format!("/raid/bases/{team}")), body).await;
    assert_eq!(status, StatusCode::OK, "{base}");
    base["id"].as_str().unwrap().to_owned()
}

async fn raise(app: &App, user: u64, base: &str) -> (StatusCode, Value) {
    app.write(user, Method::POST, &uri("/raid/alertes"), json!({ "baseId": base })).await
}

#[tokio::test]
async fn the_raid_board_is_for_the_clan() {
    let app = App::new().await;
    assert_eq!(app.get(47, &uri("/raid")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &other_uri("/raid")).await.0, StatusCode::FORBIDDEN);
    let team = alpha(&app).await;
    let (status, board) = app.get(42, &uri("/raid")).await;
    assert_eq!(status, StatusCode::OK, "{board}");
    assert_eq!(board["canManage"], false);
    assert_eq!(board["defense"], Value::Null, "aucun rôle Défense réglé");
    assert_eq!(board["limits"], json!({ "baseCooldownMinutes": 5, "hourlyLimit": 3 }));
    assert_eq!(board["teams"], json!([{ "id": team, "name": "Alpha" }]));
    assert_eq!(app.get(44, &uri("/raid")).await.1["teams"], json!([]));
    assert_eq!(app.get(45, &uri("/raid")).await.1["teams"][0]["id"], team, "le staff corrige toute base");
}

#[tokio::test]
async fn a_starter_declares_the_base_of_their_team_and_a_lieutenant_corrects_it() {
    let app = App::new().await;
    let team = alpha(&app).await;
    let path = uri(&format!("/raid/bases/{team}"));
    let spot = json!({ "district": "Fall Rock", "tier": 2, "colony": 12 });
    // Hors de l'équipe : refusé ; emplacement invalide : refus explicite.
    let (status, body) = app.write(44, Method::PUT, &path, spot.clone()).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    let wrong = json!({ "district": "Fall Rock T2", "colony": 52 });
    let (status, body) = app.write(42, Method::PUT, &path, wrong).await;
    assert_eq!((status, body["error"].as_str()), (StatusCode::UNPROCESSABLE_ENTITY, Some("La colonie va de 1 à 51.")));
    let untiered = json!({ "district": "Fall Rock", "colony": 12 });
    let (status, body) = app.write(42, Method::PUT, &path, untiered).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "un nouveau district demande son niveau");
    assert!(body["error"].as_str().unwrap().contains("précise son niveau (T1, T2 ou T3)"), "{body}");
    assert_eq!(app.write_without_csrf(42, Method::PUT, &path, spot.clone()).await, StatusCode::FORBIDDEN);

    let (status, saved) = app.write(43, Method::PUT, &path, spot).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["label"], "Fall Rock T2 · colonie 12");
    assert_eq!((saved["district"]["name"].as_str(), saved["district"]["tier"].as_i64()), (Some("Fall Rock"), Some(2)));
    assert_eq!(saved.get("plot"), None, "plus de numéro de terrain");
    assert_eq!(saved["updatedBy"]["id"], "43");
    // District connu : le niveau n'est pas redemandé ; un niveau différent est signalé.
    let known = json!({ "district": "fall rock", "colony": 3 });
    let (status, saved) = app.write(45, Method::PUT, &path, known).await;
    assert_eq!((status, saved["label"].as_str()), (StatusCode::OK, Some("Fall Rock T2 · colonie 3")), "{saved}");
    let clash = json!({ "district": "Fall Rock T3", "colony": 3 });
    let (status, body) = app.write(45, Method::PUT, &path, clash).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body["error"].as_str().unwrap().starts_with("Fall Rock est un district T2, pas T3"), "{body}");
    let (_, board) = app.get(44, &uri("/raid")).await;
    assert_eq!(board["bases"].as_array().unwrap().len(), 1, "une base par équipe");
    assert_eq!(app.journal().await, vec!["raid.base", "raid.base"]);

    let unknown = json!({ "district": "Fall Rock", "colony": 1 });
    assert_eq!(
        app.write(45, Method::PUT, &uri("/raid/bases/inconnue"), unknown).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test]
async fn an_alert_is_raised_answered_and_closed_with_the_journal() {
    let app = App::new().await;
    let team = alpha(&app).await;
    let base = base(&app, &team).await;
    assert_eq!(raise(&app, 44, "inconnue").await.0, StatusCode::NOT_FOUND);

    // Chloé, hors de l'équipe, alerte quand même : n'importe quel membre le peut.
    let (status, alert) = raise(&app, 44, &base).await;
    assert_eq!(status, StatusCode::CREATED, "{alert}");
    let id = alert["id"].as_str().unwrap().to_owned();
    assert_eq!((alert["teamName"].as_str(), alert["baseId"].as_str()), (Some("Alpha"), Some(base.as_str())));
    assert_eq!(alert["raisedBy"]["id"], "44");
    assert_eq!(alert["canClose"], true);
    assert!(alert["escalatedAt"].is_string(), "personne en jeu dans la Défense : appel tout de suite");
    assert_eq!(alert["messageUrl"], Value::Null, "aucun salon réglé");

    // Une seule alerte à la fois sur une base.
    let (status, body) = raise(&app, 42, &base).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");

    // Bruno n'a ni lancé ni répondu : il ne clôt pas ; il répond, puis il peut.
    let close = uri(&format!("/raid/alertes/{id}/cloture"));
    let repelled = json!({ "outcome": "repousse", "attacker": "  [KRA]  " });
    assert_eq!(app.get(43, &uri("/raid")).await.1["open"][0]["canClose"], false);
    assert_eq!(app.write(43, Method::POST, &close, repelled.clone()).await.0, StatusCode::FORBIDDEN);
    let arrive = uri(&format!("/raid/alertes/{id}/arrive"));
    let (status, answered) = app.write(43, Method::PUT, &arrive, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{answered}");
    assert_eq!((answered["mine"].as_bool(), answered["canClose"].as_bool()), (Some(true), Some(true)));
    assert_eq!(answered["responders"][0]["id"], "43");
    // Deux fois « J'arrive » : une seule réponse.
    let (_, again) = app.write(43, Method::PUT, &arrive, json!({})).await;
    assert_eq!(again["responders"].as_array().unwrap().len(), 1);

    let long = json!({ "outcome": "raidee", "attacker": "x".repeat(61) });
    assert_eq!(app.write(43, Method::POST, &close, long).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, closed) = app.write(43, Method::POST, &close, repelled.clone()).await;
    assert_eq!(status, StatusCode::OK, "{closed}");
    assert_eq!(closed["outcome"], "repousse");
    assert_eq!(closed["attacker"], "[KRA]");
    assert_eq!(closed["closedBy"]["id"], "43");
    assert_eq!(closed["canClose"], false);
    assert_eq!(app.write(43, Method::POST, &close, repelled).await.0, StatusCode::CONFLICT);
    assert_eq!(app.write(42, Method::PUT, &arrive, json!({})).await.0, StatusCode::CONFLICT);

    let (_, board) = app.get(42, &uri("/raid")).await;
    assert_eq!((board["open"].as_array().unwrap().len(), board["history"][0]["id"].as_str()), (0, Some(id.as_str())));
    assert_eq!(app.journal().await, vec!["raid.close", "raid.alert", "raid.base"]);

    // Fermée il y a moins de 5 min : pas de nouvelle alerte, sauf pour un Lieutenant. L'heure se lit sur le site.
    let (status, body) = raise(&app, 42, &base).await;
    let error = body["error"].as_str().unwrap_or_default();
    assert_eq!(
        (status, error.contains("<t:"), error.contains("possible à ")),
        (StatusCode::CONFLICT, false, true),
        "{body}"
    );
    assert_eq!(raise(&app, 45, &base).await.0, StatusCode::CREATED);
}

#[tokio::test]
async fn an_admin_outside_the_clan_raises_nothing_in_their_name() {
    let app = App::new().await;
    let team = alpha(&app).await;
    let base = base(&app, &team).await;
    app.grant_manage_guild(47);
    let (status, board) = app.get(47, &uri("/raid")).await;
    assert_eq!((status, board["canManage"].as_bool()), (StatusCode::OK, Some(true)), "{board}");
    assert_eq!(raise(&app, 47, &base).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    // Il voit une alerte en cours sans pouvoir la clore en son nom, même avec `raid.gerer`.
    assert_eq!(raise(&app, 44, &base).await.0, StatusCode::CREATED);
    assert_eq!(app.get(47, &uri("/raid")).await.1["open"][0]["canClose"], false);
    assert_eq!(app.get(45, &uri("/raid")).await.1["open"][0]["canClose"], true);
    let spot = json!({ "district": "Fall Rock T2", "colony": 1 });
    let path = uri(&format!("/raid/bases/{team}"));
    assert_eq!(app.write(47, Method::PUT, &path, spot).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let defense = json!({ "active": true });
    assert_eq!(app.write(47, Method::PUT, &uri("/raid/defense"), defense).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(app.get(42, &uri("/raid")).await.1["open"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn the_defense_role_needs_a_configured_role() {
    let app = App::new().await;
    let (status, body) = app.write(42, Method::PUT, &uri("/raid/defense"), json!({ "active": true })).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(body["error"].as_str().unwrap().contains("/config raid"), "{body}");
    // Rôle réglé, état déjà voulu : rien à changer, aucun appel à Discord.
    let changes = raid_config::Changes { defense_role_id: Some("9000".to_owned()), ..Default::default() };
    raid_config::update(app.db(), &GUILD.to_string(), &changes, DbTime::now()).await.unwrap();
    let (status, body) = app.write(42, Method::PUT, &uri("/raid/defense"), json!({ "active": false })).await;
    assert_eq!((status, body), (StatusCode::OK, json!({ "active": false })));
    assert_eq!(app.get(42, &uri("/raid")).await.1["defense"], false);
    // Rôle réglé mais refusé (ici introuvable ; de même s'il ouvre des droits) : jamais activé, aucun appel à Discord.
    let (status, body) = app.write(42, Method::PUT, &uri("/raid/defense"), json!({ "active": true })).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(body["error"].as_str().unwrap().contains("préviens un admin"), "{body}");
    // Hors du clan (sans rang), on peut encore couper son rôle Défense, pas l'activer.
    let (status, body) = app.write(47, Method::PUT, &uri("/raid/defense"), json!({ "active": false })).await;
    assert_eq!((status, body), (StatusCode::OK, json!({ "active": false })));
    assert_eq!(
        app.write(47, Method::PUT, &uri("/raid/defense"), json!({ "active": true })).await.0,
        StatusCode::FORBIDDEN
    );
}
