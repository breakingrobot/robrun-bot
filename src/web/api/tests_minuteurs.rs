//! Tests des routes des minuteurs : droits, garde membre, journal et bornage
//! au serveur, sur le routeur complet (voir `tests_lot1`). Sans salon réglé :
//! aucun appel à Discord.

use super::{
    tests_lot1::{App, GUILD, OTHER_GUILD, other_uri, uri},
    *,
};
use crate::modules::minuteurs::{Kind, service as minuteurs};
use serde_json::{Value, json};

async fn start(app: &App, user: u64, body: Value) -> (StatusCode, Value) {
    app.write(user, Method::POST, &uri("/minuteurs"), body).await
}

fn kind_seconds(board: &Value, kind: &str) -> i64 {
    board["kinds"].as_array().unwrap().iter().find(|k| k["kind"] == kind).unwrap()["seconds"].as_i64().unwrap()
}

#[tokio::test]
async fn the_timer_board_is_for_the_clan() {
    let app = App::new().await;
    assert_eq!(app.get(47, &uri("/minuteurs")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &other_uri("/minuteurs")).await.0, StatusCode::FORBIDDEN);
    let (status, board) = app.get(42, &uri("/minuteurs")).await;
    assert_eq!(status, StatusCode::OK, "{board}");
    assert_eq!((board["canManage"].as_bool(), board["maxActive"].as_i64()), (Some(false), Some(10)));
    assert_eq!(kind_seconds(&board, "culture"), 3600);
    assert_eq!(kind_seconds(&board, "cargo"), 1800);
    assert_eq!(board["upgrades"], json!({ "fan": false, "pump": false, "uvLamp": false, "reactor": 1, "tools": 0 }));
    assert_eq!(board["settings"].as_array().unwrap().len(), 12);
    assert_eq!(board["settings"][0]["key"], "culture");
    assert_eq!(app.get(46, &uri("/minuteurs")).await.1["canManage"], true, "un Lead règle les durées");
    assert_eq!(app.get(45, &uri("/minuteurs")).await.1["canManage"], false);
}

#[tokio::test]
async fn a_member_starts_stops_and_relaunches_their_timers() {
    let app = App::new().await;
    let (status, culture) = start(&app, 42, json!({ "kind": "culture" })).await;
    assert_eq!(status, StatusCode::CREATED, "{culture}");
    assert_eq!((culture["name"].as_str(), culture["seconds"].as_i64()), (Some("Culture"), Some(3600)));
    assert_eq!((culture["mine"].as_bool(), culture["finishedAt"].clone()), (Some(true), Value::Null));
    assert_eq!(culture["owner"]["id"], "42");
    let (_, second) = start(&app, 42, json!({ "kind": "culture" })).await;
    assert_eq!(second["name"], "Culture 2", "deux minuteurs du même nom");
    let (status, custom) = start(&app, 42, json!({ "kind": "blanchiment", "name": " Gros lot ", "minutes": 90 })).await;
    assert_eq!(status, StatusCode::CREATED, "{custom}");
    assert_eq!(
        (custom["name"].as_str(), custom["seconds"].as_i64(), custom["custom"].as_bool()),
        (Some("Gros lot"), Some(5400), Some(true))
    );

    // Saisies refusées, CSRF exigé.
    assert_eq!(start(&app, 42, json!({ "kind": "culture", "minutes": 0 })).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let long = json!({ "kind": "culture", "name": "x".repeat(41) });
    assert_eq!(start(&app, 42, long).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(start(&app, 42, json!({ "kind": "four" })).await.0, StatusCode::BAD_REQUEST);
    let body = json!({ "kind": "labo" });
    assert_eq!(app.write_without_csrf(42, Method::POST, &uri("/minuteurs"), body).await, StatusCode::FORBIDDEN);

    // Le clan voit tous les minuteurs en cours ; « mine » ne vaut que pour la personne.
    let (_, board) = app.get(44, &uri("/minuteurs")).await;
    assert_eq!(board["clan"].as_array().unwrap().len(), 3);
    assert_eq!((board["clan"][0]["mine"].as_bool(), board["mine"].as_array().unwrap().len()), (Some(false), 0));

    // Arrêter : seulement les siens.
    let id = culture["id"].as_str().unwrap();
    let path = uri(&format!("/minuteurs/{id}"));
    assert_eq!(app.write(43, Method::DELETE, &path, json!({})).await.0, StatusCode::NOT_FOUND);
    assert_eq!(app.write(42, Method::DELETE, &path, json!({})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(app.write(42, Method::DELETE, &path, json!({})).await.0, StatusCode::NOT_FOUND);

    // Relancer un minuteur terminé : de nouveau en cours, même durée saisie.
    let custom_id = custom["id"].as_str().unwrap().to_owned();
    // Lancé il y a deux heures pour 1 h 30 : échu, puis réclamé par la tâche de fond.
    let two_hours_ago = DbTime(DbTime::now().0 - jiff::SignedDuration::from_hours(2));
    let span = jiff::SignedDuration::from_mins(90);
    minuteurs::restart(app.db(), &GUILD.to_string(), "42", &custom_id, span, two_hours_ago).await.unwrap();
    assert!(minuteurs::claim(app.db(), &GUILD.to_string(), &custom_id, DbTime::now()).await.unwrap());
    let (_, board) = app.get(42, &uri("/minuteurs")).await;
    assert!(board["mine"][1]["finishedAt"].is_string(), "{board}");
    let relaunch = uri(&format!("/minuteurs/{custom_id}/relance"));
    assert_eq!(app.write(43, Method::POST, &relaunch, json!({})).await.0, StatusCode::NOT_FOUND);
    let (status, again) = app.write(42, Method::POST, &relaunch, json!({})).await;
    assert_eq!(
        (status, again["finishedAt"].clone(), again["seconds"].as_i64()),
        (StatusCode::OK, Value::Null, Some(5400))
    );
    assert!(app.journal().await.is_empty(), "les minuteurs personnels ne vont pas au journal");
}

#[tokio::test]
async fn a_member_runs_ten_timers_at_most() {
    let app = App::new().await;
    for _ in 0..10 {
        assert_eq!(start(&app, 42, json!({ "kind": "congelateur" })).await.0, StatusCode::CREATED);
    }
    let (status, body) = start(&app, 42, json!({ "kind": "congelateur" })).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(start(&app, 43, json!({ "kind": "congelateur" })).await.0, StatusCode::CREATED, "par personne");
}

#[tokio::test]
async fn upgrades_are_remembered_and_shorten_durations() {
    let app = App::new().await;
    let full = json!({ "fan": true, "pump": true, "uvLamp": true, "reactor": 3, "tools": 2 });
    let (status, saved) = app.write(42, Method::PUT, &uri("/minuteurs/ameliorations"), full.clone()).await;
    assert_eq!((status, saved), (StatusCode::OK, full));
    let (_, board) = app.get(42, &uri("/minuteurs")).await;
    assert_eq!((kind_seconds(&board, "culture"), kind_seconds(&board, "labo")), (2400, 2880));
    assert_eq!(kind_seconds(&board, "cargo"), 1080);
    assert_eq!(kind_seconds(&app.get(43, &uri("/minuteurs")).await.1, "culture"), 3600, "par personne");
    let wrong = json!({ "fan": true, "pump": true, "uvLamp": true, "reactor": 4, "tools": 2 });
    assert_eq!(
        app.write(42, Method::PUT, &uri("/minuteurs/ameliorations"), wrong).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (_, timer) = start(&app, 42, json!({ "kind": "culture" })).await;
    assert_eq!(timer["seconds"], 2400);
}

#[tokio::test]
async fn a_lead_changes_reference_durations_with_the_journal() {
    let app = App::new().await;
    let path = uri("/minuteurs/reglages/culture");
    assert_eq!(app.write(42, Method::PUT, &path, json!({ "value": 45 })).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write(45, Method::PUT, &path, json!({ "value": 45 })).await.0, StatusCode::FORBIDDEN);
    let (status, setting) = app.write(46, Method::PUT, &path, json!({ "value": 45 })).await;
    assert_eq!(status, StatusCode::OK, "{setting}");
    assert_eq!((setting["value"].as_i64(), setting["defaultValue"].as_i64()), (Some(45), Some(60)));
    assert_eq!(kind_seconds(&app.get(42, &uri("/minuteurs")).await.1, "culture"), 2700);
    assert_eq!(app.journal().await, vec!["minuteur.reglage"]);

    assert_eq!(app.write(46, Method::PUT, &path, json!({ "value": 0 })).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let unknown = uri("/minuteurs/reglages/four");
    assert_eq!(app.write(46, Method::PUT, &unknown, json!({ "value": 5 })).await.0, StatusCode::NOT_FOUND);
    assert_eq!(app.journal().await.len(), 1);
    // Réglage borné au serveur : l'autre serveur garde la valeur par défaut.
    let other = minuteurs::durations(app.db(), &OTHER_GUILD.to_string()).await.unwrap();
    assert_eq!(other.get(crate::modules::minuteurs::Setting::Culture), 60);
}

#[tokio::test]
async fn an_admin_outside_the_clan_records_nothing_in_their_name() {
    let app = App::new().await;
    app.grant_manage_guild(47);
    let (status, board) = app.get(47, &uri("/minuteurs")).await;
    assert_eq!((status, board["canManage"].as_bool()), (StatusCode::OK, Some(true)), "{board}");
    assert_eq!(start(&app, 47, json!({ "kind": "labo" })).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let upgrades = json!({ "fan": true, "pump": false, "uvLamp": false, "reactor": 1, "tools": 0 });
    assert_eq!(
        app.write(47, Method::PUT, &uri("/minuteurs/ameliorations"), upgrades).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let setting = uri("/minuteurs/reglages/culture");
    assert_eq!(app.write(47, Method::PUT, &setting, json!({ "value": 30 })).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(app.journal().await.is_empty());
}

#[tokio::test]
async fn a_timer_of_another_server_is_out_of_reach() {
    let app = App::new().await;
    let elsewhere = minuteurs::NewTimer {
        kind: Kind::Labo,
        name: "Ailleurs".to_owned(),
        duration: jiff::SignedDuration::from_mins(60),
        custom: false,
    };
    let timer = minuteurs::insert(app.db(), &OTHER_GUILD.to_string(), "42", &elsewhere, DbTime::now()).await.unwrap();
    let path = uri(&format!("/minuteurs/{}", timer.id));
    assert_eq!(app.write(42, Method::DELETE, &path, json!({})).await.0, StatusCode::NOT_FOUND);
    let relaunch = uri(&format!("/minuteurs/{}/relance", timer.id));
    assert_eq!(app.write(42, Method::POST, &relaunch, json!({})).await.0, StatusCode::NOT_FOUND);
    let (_, board) = app.get(42, &uri("/minuteurs")).await;
    assert_eq!((board["mine"].as_array().unwrap().len(), board["clan"].as_array().unwrap().len()), (0, 0));
}

#[tokio::test]
async fn a_former_member_can_still_stop_their_timers() {
    let app = App::new().await;
    let timer = minuteurs::NewTimer {
        kind: Kind::Culture,
        name: "Culture".to_owned(),
        duration: jiff::SignedDuration::from_mins(60),
        custom: false,
    };
    // Visiteur (47) : lancé quand il avait un rang, rôle perdu depuis.
    let timer = minuteurs::insert(app.db(), &GUILD.to_string(), "47", &timer, DbTime::now()).await.unwrap();
    let path = uri(&format!("/minuteurs/{}", timer.id));
    assert_eq!(app.write(47, Method::DELETE, &path, json!({})).await.0, StatusCode::NO_CONTENT);
    let relaunch = uri(&format!("/minuteurs/{}/relance", timer.id));
    assert_eq!(app.write(47, Method::POST, &relaunch, json!({})).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn relaunching_a_finished_timer_keeps_names_distinct() {
    let app = App::new().await;
    let (_, old) = start(&app, 42, json!({ "kind": "culture" })).await;
    let old_id = old["id"].as_str().unwrap().to_owned();
    let past = DbTime(DbTime::now().0 - jiff::SignedDuration::from_hours(2));
    minuteurs::restart(app.db(), &GUILD.to_string(), "42", &old_id, jiff::SignedDuration::from_mins(60), past)
        .await
        .unwrap();
    assert!(minuteurs::claim(app.db(), &GUILD.to_string(), &old_id, DbTime::now()).await.unwrap());
    let (_, fresh) = start(&app, 42, json!({ "kind": "culture" })).await;
    assert_eq!(fresh["name"], "Culture", "le terminé ne compte pas");
    let (status, again) = app.write(42, Method::POST, &uri(&format!("/minuteurs/{old_id}/relance")), json!({})).await;
    assert_eq!((status, again["name"].as_str()), (StatusCode::OK, Some("Culture 2")), "{again}");
}

#[tokio::test]
async fn no_due_message_for_an_owner_who_left_the_clan() {
    let app = App::new().await;
    let timer = minuteurs::NewTimer {
        kind: Kind::Culture,
        name: "Culture".to_owned(),
        duration: jiff::SignedDuration::from_mins(60),
        custom: false,
    };
    // Visiteur (47) : lancé quand il avait un rang, rôle membre perdu depuis.
    let timer = minuteurs::insert(app.db(), &GUILD.to_string(), "47", &timer, DbTime::now()).await.unwrap();
    let plan = crate::modules::minuteurs::notify_due(&app.ctx, &timer).await;
    assert!(plan.reached().is_empty(), "personne n'est prévenu hors du clan : {plan:?}");
}
