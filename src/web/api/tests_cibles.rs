//! Tests des routes des cibles de raid : droits, garde membre, journal et
//! bornage au serveur, sur le routeur complet (voir `tests_lot1`). Sans forum
//! réglé : aucun appel à Discord.

use super::{
    tests_lot1::{App, GUILD, OTHER_GUILD, other_uri, uri},
    *,
};
use crate::modules::{
    cibles::{
        Details,
        service::{self as cibles, NewCible},
    },
    raid::districts::{Input, Named, service as districts},
};
use axum::body::Body;
use serde_json::{Value, json};
use tower::ServiceExt as _;

/// District du serveur `guild`, ajouté au référentiel s'il est nouveau.
async fn district(app: &App, guild: &str, name: &str, tier: i64) -> Named {
    let input = Input { name: name.to_owned(), tier: Some(tier) };
    districts::resolve(app.db(), guild, &input, "lead", DbTime::now()).await.unwrap().unwrap()
}

/// Cible repérée par `author` sur le cycle en cours, dans Fall Rock T2 colonie 12, avec deux captures.
async fn spot(app: &App, cycle: &str, author: u64, name: &str) -> String {
    let details =
        Details { name: name.to_owned(), district: None, colony: 12, clan: Some("[KRA]".to_owned()), notes: None };
    let captures = [("image/png", vec![137, 80, 78, 71]), ("image/webp", vec![82, 73, 70, 70])];
    let (gid, by) = (GUILD.to_string(), author.to_string());
    let rock = district(app, &gid, "Fall Rock", 2).await;
    let new =
        NewCible { guild: &gid, cycle_id: cycle, details: &details, district: &rock, captures: &captures, by: &by };
    cibles::create(app.db(), new, DbTime::now()).await.unwrap().id
}

/// Cycle en cours avec une cible d'Elodie (42).
async fn setup(app: &App) -> (String, String) {
    let cycle = app.cycle("EU-0 1810").await;
    let id = spot(app, &cycle, 42, "Entrepôt").await;
    (cycle, id)
}

/// Lecture brute (image, CSV) : statut, type de contenu, octets.
async fn raw(app: &App, user: u64, uri: &str) -> (StatusCode, String, Vec<u8>) {
    let request = axum::http::Request::get(uri).header(header::COOKIE, app.cookie(user)).body(Body::empty()).unwrap();
    let response = crate::web::app(app.ctx.clone()).oneshot(request).await.unwrap();
    let status = response.status();
    let kind = response.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_owned();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, kind, bytes.to_vec())
}

fn names(board: &Value) -> Vec<String> {
    board["cibles"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap().to_owned()).collect()
}

#[tokio::test]
async fn targets_and_their_captures_are_for_the_clan_of_this_server() {
    let app = App::new().await;
    let (_, id) = setup(&app).await;
    assert_eq!(app.get(47, &uri("/cibles")).await.0, StatusCode::FORBIDDEN, "sans rang : rien");
    assert_eq!(app.get(42, &other_uri("/cibles")).await.0, StatusCode::FORBIDDEN);
    let (status, board) = app.get(44, &uri("/cibles")).await;
    assert_eq!(status, StatusCode::OK, "{board}");
    assert_eq!(names(&board), ["Entrepôt"]);
    let target = &board["cibles"][0];
    assert_eq!(target["label"], "Fall Rock T2 · colonie 12");
    assert_eq!(
        (target["district"]["name"].as_str(), target["district"]["tier"].as_i64()),
        (Some("Fall Rock"), Some(2))
    );
    assert_eq!(target.get("plot"), None, "plus de numéro de terrain");
    assert_eq!((target["status"].as_str(), target["clan"].as_str()), (Some("reperee"), Some("[KRA]")));
    assert_eq!(target["captures"], json!([1, 2]));
    assert_eq!(target["serverId"], "EU-0 1810");
    assert_eq!((target["canEdit"].as_bool(), board["canManage"].as_bool()), (Some(false), Some(false)));
    assert_eq!(board["canCreateOp"], false);
    assert_eq!(app.get(42, &uri("/cibles")).await.1["cibles"][0]["canEdit"], true, "l'auteur corrige sa fiche");
    let (_, staff) = app.get(45, &uri("/cibles")).await;
    assert_eq!((staff["canManage"].as_bool(), staff["canCreateOp"].as_bool()), (Some(true), Some(true)));

    let (status, kind, bytes) = raw(&app, 44, &uri(&format!("/cibles/{id}/captures/2"))).await;
    assert_eq!((status, kind.as_str(), bytes), (StatusCode::OK, "image/webp", vec![82, 73, 70, 70]));
    assert_eq!(raw(&app, 44, &uri(&format!("/cibles/{id}/captures/3"))).await.0, StatusCode::NOT_FOUND);
    // Position illisible : même 404 en français, pas le 400 texte d'axum.
    let (status, kind, bytes) = raw(&app, 44, &uri(&format!("/cibles/{id}/captures/abc"))).await;
    assert_eq!((status, kind.as_str()), (StatusCode::NOT_FOUND, "application/json; charset=utf-8"));
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["error"], "Cette capture n'existe pas (ou plus) sur ce serveur.");
    assert_eq!(raw(&app, 47, &uri(&format!("/cibles/{id}/captures/1"))).await.0, StatusCode::FORBIDDEN);
    // Une cible d'un autre serveur n'est pas visible d'ici, même par son identifiant.
    let other = {
        let details = Details { name: "Ailleurs".to_owned(), district: None, colony: 1, clan: None, notes: None };
        let gid = OTHER_GUILD.to_string();
        let rock = district(&app, &gid, "Fall Rock", 2).await;
        let cycle = crate::modules::cycle::service::open(
            app.db(),
            crate::modules::cycle::service::NewCycle {
                guild: &gid,
                server_id: "EU-0 2000",
                server_name: None,
                opened_at: DbTime::now(),
                wipe_at: DbTime::now(),
                source: crate::modules::cycle::service::WipeSource::Computed,
                by: "x",
            },
            DbTime::now(),
        )
        .await
        .unwrap();
        let crate::modules::cycle::service::Opened::New(cycle) = cycle else { panic!("cycle") };
        let new =
            NewCible { guild: &gid, cycle_id: &cycle.id, details: &details, district: &rock, captures: &[], by: "x" };
        cibles::create(app.db(), new, DbTime::now()).await.unwrap().id
    };
    assert_eq!(names(&app.get(44, &uri("/cibles")).await.1), ["Entrepôt"]);
    assert_eq!(raw(&app, 44, &uri(&format!("/cibles/{other}/captures/1"))).await.0, StatusCode::NOT_FOUND);
    let body = json!({ "status": "vide" });
    assert_eq!(
        app.write(45, Method::PUT, &uri(&format!("/cibles/{other}/statut")), body).await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn the_author_or_a_lieutenant_corrects_a_target_and_the_journal_keeps_it() {
    let app = App::new().await;
    let (_, id) = setup(&app).await;
    let path = uri(&format!("/cibles/{id}"));
    let fixed = json!({ "name": "Entrepôt rouge", "district": "Iron Gate", "tier": 1, "colony": 2, "clan": "[KRA]",
                        "notes": "Tourelles au nord" });
    let (status, body) = app.write(44, Method::PUT, &path, fixed.clone()).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "un autre soldat ne corrige pas : {body}");
    let wrong = json!({ "name": "A", "district": "Iron Gate T1", "colony": 52, "clan": "", "notes": "" });
    let (status, body) = app.write(42, Method::PUT, &path, wrong).await;
    assert_eq!((status, body["error"].as_str()), (StatusCode::UNPROCESSABLE_ENTITY, Some("La colonie va de 1 à 51.")));
    let clash = json!({ "name": "A", "district": "Fall Rock T1", "colony": 2, "clan": "", "notes": "" });
    let (status, body) = app.write(42, Method::PUT, &path, clash).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "le niveau d'un district connu ne change pas ici");
    assert!(body["error"].as_str().unwrap().starts_with("Fall Rock est un district T2, pas T1"), "{body}");
    assert_eq!(app.write_without_csrf(42, Method::PUT, &path, fixed.clone()).await, StatusCode::FORBIDDEN);
    let (status, saved) = app.write(42, Method::PUT, &path, fixed).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["label"].as_str(), Some("Iron Gate T1 · colonie 2"));
    let left: Vec<_> = districts::list(app.db(), &GUILD.to_string()).await.unwrap();
    let left: Vec<_> = left.into_iter().map(|l| l.district.label()).collect();
    assert_eq!(left, ["Iron Gate T1"], "Fall Rock ne sert plus : il quitte la liste");
    assert_eq!(saved["updatedBy"]["id"], "42");
    // District vide : celui de la fiche reste.
    let kept = json!({ "name": "Entrepôt rouge", "district": "", "colony": 5, "clan": "", "notes": "" });
    let (status, saved) = app.write(42, Method::PUT, &path, kept).await;
    assert_eq!((status, saved["label"].as_str()), (StatusCode::OK, Some("Iron Gate T1 · colonie 5")), "{saved}");

    let status_path = uri(&format!("/cibles/{id}/statut"));
    assert_eq!(app.write(44, Method::PUT, &status_path, json!({ "status": "raidee" })).await.0, StatusCode::FORBIDDEN);
    let (status, raided) = app.write(45, Method::PUT, &status_path, json!({ "status": "raidee" })).await;
    assert_eq!((status, raided["status"].as_str()), (StatusCode::OK, Some("raidee")), "{raided}");
    // Même statut : rien à journaliser.
    assert_eq!(app.write(45, Method::PUT, &status_path, json!({ "status": "raidee" })).await.0, StatusCode::OK);
    assert_eq!(app.journal().await, vec!["cible.status", "cible.update", "cible.update"]);
}

#[tokio::test]
async fn members_vote_their_interest_and_an_admin_outside_the_clan_sees_nothing() {
    let app = App::new().await;
    let (_, id) = setup(&app).await;
    let path = uri(&format!("/cibles/{id}/interet"));
    let (status, body) = app.write(43, Method::PUT, &path, json!({ "interested": true })).await;
    assert_eq!((status, body["votes"].as_i64(), body["mine"].as_bool()), (StatusCode::OK, Some(1), Some(true)));
    // Deux fois « intéressé » : un seul vote.
    let (_, again) = app.write(43, Method::PUT, &path, json!({ "interested": true })).await;
    assert_eq!(again["votes"], 1);
    let (_, other) = app.get(44, &uri("/cibles")).await;
    assert_eq!((other["cibles"][0]["votes"].as_i64(), other["cibles"][0]["mine"].as_bool()), (Some(1), Some(false)));
    let (_, removed) = app.write(43, Method::PUT, &path, json!({ "interested": false })).await;
    assert_eq!(removed["votes"], 0);

    // Données sensibles : « Gérer le serveur » n'ouvre ni la galerie, ni les captures, ni l'export hors du clan.
    app.grant_manage_guild(47);
    let (status, body) = app.get(47, &uri("/cibles")).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(raw(&app, 47, &uri(&format!("/cibles/{id}/captures/1"))).await.0, StatusCode::FORBIDDEN);
    assert_eq!(raw(&app, 47, &uri("/cibles.csv")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write(47, Method::PUT, &path, json!({ "interested": true })).await.0, StatusCode::FORBIDDEN);
    let status = json!({ "status": "vide" });
    let status_path = uri(&format!("/cibles/{id}/statut"));
    assert_eq!(app.write(47, Method::PUT, &status_path, status).await.0, StatusCode::FORBIDDEN);
    assert!(app.journal().await.is_empty(), "un vote n'est pas journalisé");
}

#[tokio::test]
async fn a_lieutenant_turns_a_target_into_a_raid_op_once() {
    let app = App::new().await;
    let (_, id) = setup(&app).await;
    let path = uri(&format!("/cibles/{id}/op"));
    let tomorrow = (DbTime::now().paris() + jiff::SignedDuration::from_hours(24)).strftime("%Y-%m-%d").to_string();
    let when = json!({ "date": tomorrow, "time": "21:00" });
    assert_eq!(app.write(42, Method::POST, &path, when.clone()).await.0, StatusCode::FORBIDDEN, "op.creer");
    let late = json!({ "date": "2020-01-01", "time": "21:00" });
    assert_eq!(app.write(45, Method::POST, &path, late).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let french = json!({ "date": "01/01/2030", "time": "21:00" });
    assert_eq!(app.write(45, Method::POST, &path, french).await.0, StatusCode::UNPROCESSABLE_ENTITY, "AAAA-MM-JJ");
    let (status, converted) = app.write(45, Method::POST, &path, when.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{converted}");
    assert_eq!(converted["status"], "planifiee");
    let op_id = converted["opId"].as_str().unwrap().to_owned();
    let (_, ops) = app.get(45, &uri("/ops")).await;
    let titles: Vec<&str> = ops["upcoming"].as_array().unwrap().iter().filter_map(|op| op["title"].as_str()).collect();
    assert_eq!(titles, ["Raid · Entrepôt"], "{ops}");
    assert_eq!(ops["upcoming"][0]["id"], op_id.as_str());
    let (status, body) = app.write(45, Method::POST, &path, when).await;
    assert_eq!(status, StatusCode::CONFLICT, "une op ouverte suffit : {body}");
    assert_eq!(app.journal().await, vec!["cible.op", "op.create"]);
}

#[tokio::test]
async fn a_wiped_target_is_read_only() {
    let app = App::new().await;
    let (cycle, id) = setup(&app).await;
    crate::modules::cycle::service::close(app.db(), &GUILD.to_string(), &cycle, DbTime::now()).await.unwrap();
    cibles::close_wiped(app.db(), DbTime::now()).await.unwrap();
    let (_, board) = app.get(42, &uri("/cibles")).await;
    assert_eq!(
        (board["cibles"][0]["closedAt"].is_string(), board["cibles"][0]["canEdit"].as_bool()),
        (true, Some(false))
    );
    let status = json!({ "status": "vide" });
    let (code, body) = app.write(42, Method::PUT, &uri(&format!("/cibles/{id}/statut")), status).await;
    assert_eq!(code, StatusCode::CONFLICT, "{body}");
    let vote = json!({ "interested": true });
    assert_eq!(app.write(43, Method::PUT, &uri(&format!("/cibles/{id}/interet")), vote).await.0, StatusCode::CONFLICT);
}

#[tokio::test]
async fn the_export_is_for_the_staff_and_journaled() {
    let app = App::new().await;
    setup(&app).await;
    assert_eq!(raw(&app, 44, &uri("/cibles.csv")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(raw(&app, 45, &other_uri("/cibles.csv")).await.0, StatusCode::FORBIDDEN);
    let (status, kind, bytes) = raw(&app, 45, &uri("/cibles.csv")).await;
    assert_eq!((status, kind.as_str()), (StatusCode::OK, "text/csv; charset=utf-8"));
    let csv = String::from_utf8(bytes).unwrap();
    let mut lines = csv.lines();
    assert_eq!(
        lines.next(),
        Some(
            "\u{feff}Nom;Serveur;District;Niveau;Colonie;Clan;Statut;Intéressés;Repérée par;Repérée le;Close le;Notes"
        )
    );
    let row = lines.next().unwrap();
    assert!(row.starts_with("Entrepôt;EU-0 1810;Fall Rock;T2;12;[KRA];Repérée;0;Elodie;"), "{row}");
    assert_eq!(app.journal().await, vec!["cible.export"]);
}
