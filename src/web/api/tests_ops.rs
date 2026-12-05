//! Tests des routes des ops : droits, garde membre, journal, absences,
//! assiduité et export calendrier, sur le routeur complet (voir `tests_lot1`).

use super::{
    tests_lot1::{App, other_uri, uri},
    *,
};
use crate::util::time::TIMEZONE;
use axum::body::Body;
use serde_json::{Value, json};
use tower::ServiceExt as _;

/// Demain, heure de Paris (`YYYY-MM-DD`).
fn tomorrow() -> String {
    (DbTime::now().0.with_timezone(&TIMEZONE).date_naive() + chrono::Duration::days(1)).to_string()
}

/// Op de raid créée demain à 21 h par la Lieutenante (45).
async fn raid(app: &App) -> String {
    let body = json!({ "kind": "raid", "title": "Base nord", "date": tomorrow(), "time": "21:00" });
    let (status, op) = app.write(45, Method::POST, &uri("/ops"), body).await;
    assert_eq!(status, StatusCode::CREATED, "{op}");
    op["id"].as_str().unwrap().to_owned()
}

fn upcoming(board: &Value, id: &str) -> Value {
    board["upcoming"].as_array().unwrap().iter().find(|op| op["id"] == id).cloned().expect("op listée")
}

#[tokio::test]
async fn the_ops_board_is_for_the_clan() {
    let app = App::new().await;
    assert_eq!(app.get(47, &uri("/ops")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &other_uri("/ops")).await.0, StatusCode::FORBIDDEN);
    let (status, board) = app.get(42, &uri("/ops")).await;
    assert_eq!(status, StatusCode::OK, "{board}");
    assert_eq!(board["canCreate"], false);
    assert_eq!(board["canSeeAttendance"], false);
    assert_eq!(board["kinds"].as_array().unwrap().len(), 5);
    assert_eq!(board["kinds"][0]["sizes"], json!([3, 6, 12]));
    assert!(board["kinds"][0]["nextCombat"].is_string());
    let (_, board) = app.get(45, &uri("/ops")).await;
    assert_eq!(board["canCreate"], true);
    assert_eq!(board["canSeeAttendance"], true);
}

#[tokio::test]
async fn an_admin_outside_the_clan_sees_the_ops_but_answers_nothing_in_their_name() {
    let app = App::new().await;
    let id = raid(&app).await;
    app.grant_manage_guild(47);
    let (status, board) = app.get(47, &uri("/ops")).await;
    assert_eq!((status, board["canCreate"].as_bool()), (StatusCode::OK, Some(true)), "{board}");
    let answer = uri(&format!("/ops/{id}/reponse"));
    let (status, body) = app.write(47, Method::PUT, &answer, json!({ "status": "present" })).await;
    assert_eq!(
        (status, body["error"].as_str().is_some_and(|e| e.contains("Visiteur"))),
        (StatusCode::UNPROCESSABLE_ENTITY, true),
        "{body}"
    );
    let absence = json!({ "startsOn": tomorrow() });
    assert_eq!(app.write(47, Method::POST, &uri("/absences"), absence).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let (_, board) = app.get(42, &uri("/ops")).await;
    assert_eq!(upcoming(&board, &id)["responses"], json!([]));
}

#[tokio::test]
async fn a_lieutenant_creates_and_closes_an_op_and_the_journal_follows() {
    let app = App::new().await;
    let body = json!({ "kind": "raid", "date": tomorrow(), "time": "21:00" });
    assert_eq!(app.write(42, Method::POST, &uri("/ops"), body).await.0, StatusCode::FORBIDDEN);
    let bad = json!({ "kind": "commerce", "date": tomorrow(), "time": "21:00", "size": 5 });
    assert_eq!(app.write(45, Method::POST, &uri("/ops"), bad).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let bad_date = json!({ "kind": "raid", "date": "12/12/2026", "time": "21:00" });
    assert_eq!(app.write(45, Method::POST, &uri("/ops"), bad_date).await.0, StatusCode::UNPROCESSABLE_ENTITY);

    let id = raid(&app).await;
    assert_eq!(app.journal().await, vec!["op.create"]);
    let (_, board) = app.get(42, &uri("/ops")).await;
    let op = upcoming(&board, &id);
    assert_eq!(op["label"], "💣 Raid · Base nord");
    assert_eq!(op["createdBy"]["name"], "Lina");
    assert_eq!(op["messageUrl"], Value::Null, "aucun salon des ops réglé");

    let close = |outcome: &str| json!({ "outcome": outcome, "note": "Butin : 3 caisses" });
    let path = uri(&format!("/ops/{id}/cloture"));
    assert_eq!(app.write(42, Method::POST, &path, close("reussie")).await.0, StatusCode::FORBIDDEN);
    let (status, closed) = app.write(45, Method::POST, &path, close("reussie")).await;
    assert_eq!(status, StatusCode::OK, "{closed}");
    assert_eq!(closed["outcome"], "reussie");
    assert_eq!(closed["resultNote"], "Butin : 3 caisses");
    assert_eq!(app.write(45, Method::POST, &path, close("annulee")).await.0, StatusCode::CONFLICT);
    assert_eq!(app.journal().await, vec!["op.close", "op.create"]);

    let (_, board) = app.get(42, &uri("/ops")).await;
    assert!(board["upcoming"].as_array().unwrap().is_empty());
    assert_eq!(board["past"][0]["id"], id);
    let unknown = uri("/ops/inconnue/cloture");
    assert_eq!(app.write(45, Method::POST, &unknown, close("reussie")).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn members_answer_and_the_composition_follows_the_teams() {
    let app = App::new().await;
    let cycle = app.cycle("EU-0 1810").await;
    app.team(&cycle, "Alpha", 42, &[43, 44]).await;
    let id = raid(&app).await;
    let path = uri(&format!("/ops/{id}/reponse"));
    assert_eq!(app.write(47, Method::PUT, &path, json!({ "status": "present" })).await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        app.write_without_csrf(42, Method::PUT, &path, json!({ "status": "present" })).await,
        StatusCode::FORBIDDEN
    );

    let (status, op) = app.write(42, Method::PUT, &path, json!({ "status": "present" })).await;
    assert_eq!(status, StatusCode::OK, "{op}");
    assert_eq!(op["mine"], "present");
    app.write(43, Method::PUT, &path, json!({ "status": "retard" })).await;
    let (_, op) = app.write(44, Method::PUT, &path, json!({ "status": "absent" })).await;
    assert_eq!(op["counts"], json!({ "present": 1, "retard": 1, "absent": 1 }));
    assert_eq!(op["mine"], "absent");
    assert_eq!(op["server"], "EU-0 1810 · Burning Peak");
    let team = &op["composition"]["teams"][0];
    assert_eq!(team["name"], "Alpha");
    assert_eq!(team["missing"], 1, "{team}");
    assert_eq!(team["titulaires"][2]["status"], "absent");

    app.write(45, Method::POST, &uri(&format!("/ops/{id}/cloture")), json!({ "outcome": "annulee" })).await;
    let (status, _) = app.write(42, Method::PUT, &path, json!({ "status": "retard" })).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(app.journal().await, vec!["op.cancel", "op.create"]);
}

#[tokio::test]
async fn an_absence_marks_the_ops_of_the_period_until_it_is_removed() {
    let app = App::new().await;
    let id = raid(&app).await;
    let body = json!({ "startsOn": tomorrow(), "reason": "Vacances" });
    assert_eq!(app.write(47, Method::POST, &uri("/absences"), body.clone()).await.0, StatusCode::FORBIDDEN);
    let backwards = json!({ "startsOn": tomorrow(), "endsOn": "2020-01-01" });
    assert_eq!(app.write(42, Method::POST, &uri("/absences"), backwards).await.0, StatusCode::UNPROCESSABLE_ENTITY);

    let (status, added) = app.write(42, Method::POST, &uri("/absences"), body).await;
    assert_eq!(status, StatusCode::CREATED, "{added}");
    assert_eq!(added["applied"], 1);
    let absence = added["absence"]["id"].as_str().unwrap().to_owned();
    let (_, board) = app.get(42, &uri("/ops")).await;
    let op = upcoming(&board, &id);
    assert_eq!(op["mine"], "absent");
    assert_eq!(op["responses"][0]["fromAbsence"], true);
    let (_, mine) = app.get(42, &uri("/absences")).await;
    assert_eq!(mine["items"][0]["reason"], "Vacances");
    assert!(app.get(43, &uri("/absences")).await.1["items"].as_array().unwrap().is_empty());

    // Assiduité et absences de tous : Lieutenants.
    assert_eq!(app.get(42, &uri("/ops/assiduite")).await.0, StatusCode::FORBIDDEN);
    let (status, attendance) = app.get(45, &uri("/ops/assiduite?jours=7")).await;
    assert_eq!(status, StatusCode::OK, "{attendance}");
    assert_eq!(attendance["days"], 7);
    assert_eq!(attendance["absences"][0]["member"]["name"], "Elodie");
    assert!(attendance["rows"].as_array().unwrap().iter().any(|row| row["member"]["id"] == "42"));
    assert_eq!(app.get(45, &uri("/ops/assiduite?jours=0")).await.0, StatusCode::UNPROCESSABLE_ENTITY);

    let path = uri(&format!("/absences/{absence}"));
    assert_eq!(app.write(43, Method::DELETE, &path, Value::Null).await.0, StatusCode::NOT_FOUND);
    assert_eq!(app.write(42, Method::DELETE, &path, Value::Null).await.0, StatusCode::NO_CONTENT);
    let (_, board) = app.get(42, &uri("/ops")).await;
    assert_eq!(upcoming(&board, &id)["mine"], Value::Null);
}

#[tokio::test]
async fn closed_ops_count_in_the_attendance() {
    let app = App::new().await;
    let id = raid(&app).await;
    app.write(42, Method::PUT, &uri(&format!("/ops/{id}/reponse")), json!({ "status": "retard" })).await;
    app.write(45, Method::POST, &uri(&format!("/ops/{id}/cloture")), json!({ "outcome": "echouee" })).await;
    let (_, attendance) = app.get(46, &uri("/ops/assiduite")).await;
    assert_eq!(attendance["ops"], 1);
    let row = |id: &str| attendance["rows"].as_array().unwrap().iter().find(|r| r["member"]["id"] == id).cloned();
    assert_eq!(row("42").unwrap()["rate"], 100);
    assert_eq!(row("42").unwrap()["retard"], 1);
    assert_eq!(row("43").unwrap()["unanswered"], 1);
    assert_eq!(row("43").unwrap()["rate"], 0);
}

#[tokio::test]
async fn the_calendar_export_is_an_icalendar_file() {
    let app = App::new().await;
    raid(&app).await;
    let request = |user: u64| {
        axum::http::Request::get(uri("/ops.ics")).header(header::COOKIE, app.cookie(user)).body(Body::empty()).unwrap()
    };
    let response = crate::web::app(app.ctx.clone()).oneshot(request(47)).await.unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let response = crate::web::app(app.ctx.clone()).oneshot(request(42)).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "text/calendar; charset=utf-8");
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(text.starts_with("BEGIN:VCALENDAR\r\n"), "{text}");
    assert!(text.contains("SUMMARY:💣 Raid · Base nord\r\n"));
    assert!(text.contains("X-WR-CALNAME:Ops · Clan\r\n"));
}
