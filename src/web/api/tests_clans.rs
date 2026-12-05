//! Tests des routes des clans adverses : droits (Soldat lit, Lieutenant écrit,
//! Lead fixe le statut), garde membre, journal, bornage au serveur, et
//! historique tiré des alertes raid closes, sur le routeur complet (voir
//! `tests_lot1`).

use super::{
    tests_lot1::{App, other_uri, uri},
    *,
};
use serde_json::{Value, json};

async fn add(app: &App, user: u64, body: Value) -> (StatusCode, Value) {
    app.write(user, Method::POST, &uri("/clans"), body).await
}

/// « Les Krakens » [KRA], ajoutés neutres par Lina (Lieutenant) ; renvoie l'identifiant.
async fn krakens(app: &App) -> String {
    let (status, clan) = add(app, 45, json!({ "name": "Les Krakens", "tag": "[KRA]" })).await;
    assert_eq!(status, StatusCode::CREATED, "{clan}");
    clan["id"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn soldiers_read_the_clans_and_lieutenants_write_them() {
    let app = App::new().await;
    assert_eq!(app.get(47, &uri("/clans")).await.0, StatusCode::FORBIDDEN, "hors du clan");
    assert_eq!(app.get(42, &other_uri("/clans")).await.0, StatusCode::FORBIDDEN, "autre serveur");
    let (status, board) = app.get(42, &uri("/clans")).await;
    assert_eq!(status, StatusCode::OK, "{board}");
    assert_eq!((board["canManage"].as_bool(), board["canSetStatus"].as_bool()), (Some(false), Some(false)));

    // Un Soldat n'ajoute pas ; un Lieutenant ajoute, neutre seulement ; un Lead fixe le statut.
    assert_eq!(add(&app, 42, json!({ "name": "Zoo" })).await.0, StatusCode::FORBIDDEN);
    let hostile = json!({ "name": "Zoo", "status": "hostile" });
    let (status, body) = add(&app, 45, hostile.clone()).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(
        app.write_without_csrf(45, Method::POST, &uri("/clans"), json!({ "name": "Zoo" })).await,
        StatusCode::FORBIDDEN
    );
    let id = krakens(&app).await;
    assert_eq!(add(&app, 46, hostile).await.0, StatusCode::CREATED);
    let (status, body) = add(&app, 46, json!({ "name": "les krakens" })).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(add(&app, 45, json!({ "name": "X", "tag": "K" })).await.0, StatusCode::UNPROCESSABLE_ENTITY);

    let (_, board) = app.get(42, &uri("/clans")).await;
    let names: Vec<&str> = board["clans"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Les Krakens", "Zoo"]);
    assert_eq!(board["clans"][0]["tag"], "KRA");
    assert_eq!(board["clans"][0]["status"], "neutre");
    assert_eq!(app.get(45, &uri("/clans")).await.1["canManage"], true);

    // Renommer : Lieutenant ; statut : Lead seulement.
    let path = uri(&format!("/clans/{id}"));
    assert_eq!(
        app.write(42, Method::PUT, &path, json!({ "name": "Krakens", "tag": null })).await.0,
        StatusCode::FORBIDDEN
    );
    let (status, edited) = app.write(45, Method::PUT, &path, json!({ "name": "Les Krakens", "tag": "KRK" })).await;
    assert_eq!((status, edited["tag"].as_str()), (StatusCode::OK, Some("KRK")), "{edited}");
    let status_path = uri(&format!("/clans/{id}/statut"));
    assert_eq!(app.write(45, Method::PUT, &status_path, json!({ "status": "hostile" })).await.0, StatusCode::FORBIDDEN);
    let (status, changed) = app.write(46, Method::PUT, &status_path, json!({ "status": "treve" })).await;
    assert_eq!((status, changed["status"].as_str()), (StatusCode::OK, Some("treve")), "{changed}");
    assert_eq!(app.journal().await, vec!["clan.status", "clan.edit", "clan.create", "clan.create"]);

    // Supprimer : Lead.
    assert_eq!(app.write(45, Method::DELETE, &path, json!({})).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write(46, Method::DELETE, &path, json!({})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(app.get(42, &path).await.0, StatusCode::NOT_FOUND);
    assert_eq!(app.journal().await[0], "clan.delete");
}

#[tokio::test]
async fn staff_notes_and_clashes_are_journaled_and_visible_to_soldiers() {
    let app = App::new().await;
    let id = krakens(&app).await;
    let notes = uri(&format!("/clans/{id}/notes"));
    assert_eq!(app.write(42, Method::POST, &notes, json!({ "body": "Base au D3" })).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write(45, Method::POST, &notes, json!({ "body": "  " })).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, note) = app.write(45, Method::POST, &notes, json!({ "body": "Base au D3" })).await;
    assert_eq!(status, StatusCode::CREATED, "{note}");
    assert_eq!(note["author"]["id"], "45");

    let clashes = uri(&format!("/clans/{id}/affrontements"));
    let future = json!({ "outcome": "victoire", "date": "2099-01-01" });
    assert_eq!(app.write(45, Method::POST, &clashes, future).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let won = json!({ "outcome": "victoire", "date": "2026-11-30", "time": "21:00", "note": "3v3" });
    assert_eq!(app.write(42, Method::POST, &clashes, won.clone()).await.0, StatusCode::FORBIDDEN);
    let (status, clash) = app.write(45, Method::POST, &clashes, won).await;
    assert_eq!(status, StatusCode::CREATED, "{clash}");
    assert_eq!((clash["source"].as_str(), clash["outcome"].as_str()), (Some("manuel"), Some("victoire")));

    // Un Soldat lit la fiche entière.
    let (status, detail) = app.get(42, &uri(&format!("/clans/{id}"))).await;
    assert_eq!(status, StatusCode::OK, "{detail}");
    assert_eq!(detail["notes"][0]["body"], "Base au D3");
    assert_eq!(detail["clashes"][0]["note"], "3v3");
    assert_eq!(detail["tally"], json!({ "victories": 1, "defeats": 0, "draws": 0 }));
    assert_eq!(app.get(42, &uri("/clans")).await.1["clans"][0]["notes"], 1);

    // Retraits : Lieutenant, journalisés ; une note d'un autre clan ou serveur est introuvable.
    let note_path = uri(&format!("/clans/{id}/notes/{}", note["id"].as_str().unwrap()));
    assert_eq!(app.write(42, Method::DELETE, &note_path, json!({})).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write(45, Method::DELETE, &note_path, json!({})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(app.write(45, Method::DELETE, &note_path, json!({})).await.0, StatusCode::NOT_FOUND);
    let clash_path = uri(&format!("/clans/{id}/affrontements/{}", clash["sourceId"].as_str().unwrap()));
    assert_eq!(app.write(45, Method::DELETE, &clash_path, json!({})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(
        app.journal().await,
        vec!["clan.clash_delete", "clan.note_delete", "clan.clash", "clan.note", "clan.create"]
    );
}

#[tokio::test]
async fn an_admin_outside_the_clan_reads_but_writes_nothing_in_their_name() {
    let app = App::new().await;
    let id = krakens(&app).await;
    app.grant_manage_guild(47);
    let (status, board) = app.get(47, &uri("/clans")).await;
    assert_eq!((status, board["canSetStatus"].as_bool()), (StatusCode::OK, Some(true)), "{board}");
    assert_eq!(add(&app, 47, json!({ "name": "Zoo" })).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let notes = uri(&format!("/clans/{id}/notes"));
    assert_eq!(app.write(47, Method::POST, &notes, json!({ "body": "x" })).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let status_path = uri(&format!("/clans/{id}/statut"));
    assert_eq!(
        app.write(47, Method::PUT, &status_path, json!({ "status": "allie" })).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(app.journal().await, vec!["clan.create"]);
}

#[tokio::test]
async fn a_clan_of_another_server_stays_out_of_reach() {
    let app = App::new().await;
    let id = krakens(&app).await;
    // Même identifiant, autre serveur : refusé avant tout (personne n'en est membre).
    assert_eq!(app.get(42, &other_uri(&format!("/clans/{id}"))).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &uri("/clans/inconnu")).await.0, StatusCode::NOT_FOUND);
    let notes = uri("/clans/inconnu/notes");
    assert_eq!(app.write(45, Method::POST, &notes, json!({ "body": "x" })).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_closed_raid_alert_naming_the_clan_joins_its_history() {
    let app = App::new().await;
    let id = krakens(&app).await;
    let cycle = app.cycle("EU-0 1810").await;
    let team = app.team(&cycle, "Alpha", 42, &[43]).await;
    let spot = json!({ "district": 3, "colony": 12, "plot": "7B" });
    let (_, base) = app.write(42, Method::PUT, &uri(&format!("/raid/bases/{team}")), spot).await;
    let (_, alert) = app.write(42, Method::POST, &uri("/raid/alertes"), json!({ "baseId": base["id"] })).await;
    let close = uri(&format!("/raid/alertes/{}/cloture", alert["id"].as_str().unwrap()));
    let (status, _) = app.write(42, Method::POST, &close, json!({ "outcome": "raidee", "attacker": "[kra]" })).await;
    assert_eq!(status, StatusCode::OK);

    let (_, detail) = app.get(42, &uri(&format!("/clans/{id}"))).await;
    assert_eq!(detail["clashes"][0]["source"], "alerte", "{detail}");
    assert_eq!(detail["clashes"][0]["outcome"], "defaite");
    assert_eq!(detail["clashes"][0]["sourceId"], alert["id"]);
    let (_, board) = app.get(42, &uri("/clans")).await;
    assert_eq!(board["clans"][0]["tally"]["defeats"], 1);
    assert!(board["clans"][0]["lastClashAt"].is_string());
}
