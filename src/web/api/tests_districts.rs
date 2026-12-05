//! Tests des routes des districts : lecture pour le clan, corrections et retraits
//! du staff (`raid.districts`, Lead), journal et bornage au serveur, sur le
//! routeur complet (voir `tests_lot1`). Sans salon ni forum réglés : aucun appel
//! à Discord.

use super::{
    tests_lot1::{App, other_uri, uri},
    *,
};
use serde_json::{Value, json};

/// Base d'Alpha (Elodie, 42) déclarée dans un district nouveau ; renvoie l'identifiant du district.
async fn declared(app: &App, district: &str) -> String {
    let cycle = app.cycle("EU-0 1810").await;
    let team = app.team(&cycle, "Alpha", 42, &[43]).await;
    let body = json!({ "district": district, "colony": 12 });
    let (status, base) = app.write(42, Method::PUT, &uri(&format!("/raid/bases/{team}")), body).await;
    assert_eq!(status, StatusCode::OK, "{base}");
    base["district"]["id"].as_str().unwrap().to_owned()
}

fn labels(list: &Value) -> Vec<String> {
    list["districts"].as_array().unwrap().iter().map(|d| d["label"].as_str().unwrap().to_owned()).collect()
}

#[tokio::test]
async fn the_clan_reads_the_districts_declared_on_its_server() {
    let app = App::new().await;
    declared(&app, "Fall Rock T2").await;
    assert_eq!(app.get(47, &uri("/raid/districts")).await.0, StatusCode::FORBIDDEN, "sans rang : rien");
    assert_eq!(app.get(42, &other_uri("/raid/districts")).await.0, StatusCode::FORBIDDEN);
    let (status, list) = app.get(44, &uri("/raid/districts")).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(labels(&list), ["Fall Rock T2"]);
    assert_eq!((list["districts"][0]["bases"].as_i64(), list["districts"][0]["cibles"].as_i64()), (Some(1), Some(0)));
    assert_eq!(list["canManage"], false);
    assert_eq!(app.get(45, &uri("/raid/districts")).await.1["canManage"], false, "un Lieutenant ne corrige pas");
    assert_eq!(app.get(46, &uri("/raid/districts")).await.1["canManage"], true, "un Lead corrige");
}

#[tokio::test]
async fn a_lead_corrects_merges_and_removes_districts_with_the_journal() {
    let app = App::new().await;
    let typo = declared(&app, "Fall Rok T3").await;
    let path = uri(&format!("/raid/districts/{typo}"));
    let fixed = json!({ "name": "Fall Rock", "tier": 2 });
    assert_eq!(app.write(45, Method::PUT, &path, fixed.clone()).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write_without_csrf(46, Method::PUT, &path, fixed.clone()).await, StatusCode::FORBIDDEN);
    let bad_tier = json!({ "name": "Fall Rock", "tier": 4 });
    let (status, body) = app.write(46, Method::PUT, &path, bad_tier).await;
    assert_eq!(
        (status, body["error"].as_str()),
        (StatusCode::UNPROCESSABLE_ENTITY, Some("Le niveau d'un district va de T1 à T3."))
    );
    let unknown = uri("/raid/districts/inconnu");
    assert_eq!(app.write(46, Method::PUT, &unknown, fixed.clone()).await.0, StatusCode::NOT_FOUND);

    let (status, saved) = app.write(46, Method::PUT, &path, fixed).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!((saved["district"]["label"].as_str(), saved["merged"].as_bool()), (Some("Fall Rock T2"), Some(false)));
    assert_eq!(app.get(42, &uri("/raid")).await.1["bases"][0]["label"], "Fall Rock T2 · colonie 12", "la base suit");

    // Un doublon saisi plus tard se fusionne en le renommant : la base de Bravo y passe.
    let cycle = app.cycle("EU-0 1810").await;
    let bravo = app.team(&cycle, "Bravo", 44, &[]).await;
    let body = json!({ "district": "Fall  Rock2", "tier": 2, "colony": 3 });
    let (_, base) = app.write(44, Method::PUT, &uri(&format!("/raid/bases/{bravo}")), body).await;
    let twin = base["district"]["id"].as_str().unwrap().to_owned();
    let merge = json!({ "name": "fall rock", "tier": 2 });
    let (status, merged) = app.write(46, Method::PUT, &uri(&format!("/raid/districts/{twin}")), merge).await;
    assert_eq!((status, merged["merged"].as_bool()), (StatusCode::OK, Some(true)), "{merged}");
    assert_eq!(merged["district"]["id"], typo, "le district gardé est l'ancien");
    let (_, list) = app.get(42, &uri("/raid/districts")).await;
    assert_eq!((labels(&list), list["districts"][0]["bases"].as_i64()), (vec!["fall rock T2".to_owned()], Some(2)));

    // Retrait : refusé tant qu'une base s'en sert ; un district inutilisé part.
    let (status, body) = app.write(46, Method::DELETE, &path, json!({})).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(body["error"].as_str().unwrap().contains("sert encore (2 base(s), 0 cible(s))"), "{body}");
    let cycle = app.cycle("EU-0 1810").await;
    let charlie = app.team(&cycle, "Charlie", 45, &[]).await;
    let body = json!({ "district": "Iron Gate T1", "colony": 3 });
    let (_, base) = app.write(45, Method::PUT, &uri(&format!("/raid/bases/{charlie}")), body).await;
    let gate = base["district"]["id"].as_str().unwrap().to_owned();
    let back = json!({ "district": "Fall Rock", "colony": 3 });
    assert_eq!(app.write(45, Method::PUT, &uri(&format!("/raid/bases/{charlie}")), back).await.0, StatusCode::OK);
    let gate_path = uri(&format!("/raid/districts/{gate}"));
    assert_eq!(app.write(45, Method::DELETE, &gate_path, json!({})).await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        app.write(46, Method::DELETE, &other_uri(&format!("/raid/districts/{gate}")), json!({})).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(app.write(46, Method::DELETE, &gate_path, json!({})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(app.write(46, Method::DELETE, &gate_path, json!({})).await.0, StatusCode::NOT_FOUND);
    let journal = app.journal().await;
    assert_eq!(
        journal.iter().filter(|a| a.starts_with("raid.district")).collect::<Vec<_>>(),
        ["raid.district_remove", "raid.district", "raid.district"]
    );
}
