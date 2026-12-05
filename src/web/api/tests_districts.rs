//! Tests des routes des districts : lecture pour le clan, corrections et retraits
//! du staff (`raid.districts`, Lead), journal et bornage au serveur, sur le
//! routeur complet (voir `tests_lot1`). Sans salon ni forum réglés : aucun appel
//! à Discord.

use super::{
    tests_lot1::{App, GUILD, other_uri, uri},
    *,
};
use crate::modules::raid::districts::{Input, service as districts};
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
    assert_eq!((&list["canManage"], &list["districts"][0]["createdBy"]), (&json!(false), &Value::Null));
    assert_eq!(app.get(45, &uri("/raid/districts")).await.1["canManage"], false, "un Lieutenant ne corrige pas");
    let (_, staff) = app.get(46, &uri("/raid/districts")).await;
    assert_eq!(staff["canManage"], true, "un Lead corrige");
    assert_eq!(staff["districts"][0]["createdBy"]["id"], "42", "le premier déclarant, qui a fixé le niveau");
    // Admin sans rang : l'alerte raid lui est ouverte, pas les cibles (compteur masqué) ni la correction (stricte).
    app.grant_manage_guild(47);
    let (status, admin) = app.get(47, &uri("/raid/districts")).await;
    assert_eq!(status, StatusCode::OK, "{admin}");
    assert_eq!((&admin["districts"][0]["bases"], &admin["districts"][0]["cibles"]), (&json!(1), &Value::Null));
    assert_eq!(admin["canManage"], false);
}

#[tokio::test]
async fn a_district_left_by_its_last_base_disappears_and_a_refused_declaration_adds_none() {
    let app = App::new().await;
    let cycle = app.cycle("EU-0 1810").await;
    let alpha = app.team(&cycle, "Alpha", 42, &[43]).await;
    // Équipe inconnue : refusé avant d'ajouter le district.
    let body = json!({ "district": "Iron Gate T1", "colony": 3 });
    assert_ne!(app.write(45, Method::PUT, &uri("/raid/bases/inconnue"), body.clone()).await.0, StatusCode::OK);
    assert_eq!(labels(&app.get(42, &uri("/raid/districts")).await.1), Vec::<String>::new());

    let path = uri(&format!("/raid/bases/{alpha}"));
    assert_eq!(app.write(42, Method::PUT, &path, body).await.0, StatusCode::OK);
    let moved = json!({ "district": "Fall Rock T2", "colony": 3 });
    assert_eq!(app.write(42, Method::PUT, &path, moved).await.0, StatusCode::OK);
    assert_eq!(labels(&app.get(42, &uri("/raid/districts")).await.1), ["Fall Rock T2"], "Iron Gate ne sert plus");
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
    // Sans niveau : le district gardé garde le sien, et son nom.
    let merge = json!({ "name": "fall rock" });
    let (status, merged) = app.write(46, Method::PUT, &uri(&format!("/raid/districts/{twin}")), merge).await;
    assert_eq!((status, merged["merged"].as_bool()), (StatusCode::OK, Some(true)), "{merged}");
    assert_eq!(merged["district"]["id"], typo, "le district gardé est l'ancien");
    let (_, list) = app.get(42, &uri("/raid/districts")).await;
    assert_eq!((labels(&list), list["districts"][0]["bases"].as_i64()), (vec!["Fall Rock T2".to_owned()], Some(2)));
    // Rien à changer : ni écriture ni journal.
    let same = json!({ "name": "Fall Rock", "tier": 2 });
    let (status, unchanged) = app.write(46, Method::PUT, &path, same).await;
    assert_eq!((status, unchanged["changed"].as_bool()), (StatusCode::OK, Some(false)), "{unchanged}");

    // Retrait : refusé tant qu'une base s'en sert ; un district inutilisé part.
    let (status, body) = app.write(46, Method::DELETE, &path, json!({})).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(body["error"].as_str().unwrap().contains("sert encore (2 base(s), 0 cible(s))"), "{body}");
    // Un district resté sans base ni cible (d'avant le ménage automatique) se retire.
    let input = Input { name: "Iron Gate".to_owned(), tier: Some(1) };
    let gate = districts::resolve(app.db(), &GUILD.to_string(), &input, "46", DbTime::now()).await.unwrap().unwrap().id;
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
