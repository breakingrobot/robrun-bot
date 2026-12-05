//! Tests des routes de l'encyclopédie : lecture par le clan, corrections
//! réservées à `encyclopedie.modifier`, garde membre, journal et bornage au
//! serveur, sur le routeur complet (voir `tests_lot1`).

use super::{
    tests_lot1::{App, other_uri, uri},
    *,
};
use serde_json::{Value, json};

fn find<'a>(page: &'a Value, name: &str) -> &'a Value {
    page["fiches"].as_array().unwrap().iter().find(|f| f["name"] == name).unwrap_or(&Value::Null)
}

#[tokio::test]
async fn the_encyclopedia_is_read_by_the_clan_with_its_seed_data() {
    let app = App::new().await;
    assert_eq!(app.get(47, &uri("/encyclopedie")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &other_uri("/encyclopedie")).await.0, StatusCode::FORBIDDEN);
    let (status, page) = app.get(42, &uri("/encyclopedie")).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!((page["canEdit"].as_bool(), page["canLaunchOp"].as_bool()), (Some(false), Some(false)));
    let bank = find(&page, "Looty Bay Bank");
    assert_eq!(bank["kind"], "braquage");
    assert_eq!((bank["price"].as_i64(), bank["durationSeconds"].as_i64()), (Some(424_000), Some(378)));
    assert_eq!(bank["material"], json!(["ID Card", "Drill", "Mini Drill"]));
    assert_eq!((bank["checkedOn"].as_str(), &bank["updatedBy"]), (Some("2026-11-20"), &Value::Null));
    assert_eq!(find(&page, "Drill")["price"], Value::Null, "prix inconnu : vide");
    let bareme = &page["bareme"];
    assert_eq!(bareme["stolenPercent"], json!([100, 110, 120, 135, 150]));
    assert_eq!((bareme["jailYearCost"].as_i64(), bareme["jailYearsMax"].as_i64()), (Some(500_000), Some(40)));
    let (_, staff) = app.get(45, &uri("/encyclopedie")).await;
    assert_eq!((staff["canEdit"].as_bool(), staff["canLaunchOp"].as_bool()), (Some(true), Some(true)));
}

#[tokio::test]
async fn a_lieutenant_adds_corrects_and_deletes_fiches_with_the_journal() {
    let app = App::new().await;
    let troc = json!({ "kind": "troc", "name": "Gilet", "gives": "2 bijoux", "material": [] });
    // Un Soldat ne corrige pas ; une saisie invalide dit quoi faire ; sans en-tête CSRF : refusé.
    assert_eq!(app.write(42, Method::POST, &uri("/encyclopedie/fiches"), troc.clone()).await.0, StatusCode::FORBIDDEN);
    let map = json!({ "kind": "carte", "name": "Ville", "material": [] });
    let (status, body) = app.write(45, Method::POST, &uri("/encyclopedie/fiches"), map).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["error"].as_str().unwrap().contains("lien"), "{body}");
    assert_eq!(
        app.write_without_csrf(45, Method::POST, &uri("/encyclopedie/fiches"), troc.clone()).await,
        StatusCode::FORBIDDEN
    );

    let (status, created) = app.write(45, Method::POST, &uri("/encyclopedie/fiches"), troc.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!((created["gives"].as_str(), created["updatedBy"]["id"].as_str()), (Some("2 bijoux"), Some("45")));
    assert!(created["checkedOn"].is_string());
    assert_eq!(app.write(45, Method::POST, &uri("/encyclopedie/fiches"), troc).await.0, StatusCode::CONFLICT);

    let id = created["id"].as_str().unwrap();
    let path = uri(&format!("/encyclopedie/fiches/{id}"));
    let fixed =
        json!({ "kind": "troc", "name": "Gilet lourd", "gives": "3 bijoux", "material": [], "notes": "Le soir" });
    let (status, saved) = app.write(46, Method::PUT, &path, fixed.clone()).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!((saved["name"].as_str(), saved["updatedBy"]["id"].as_str()), (Some("Gilet lourd"), Some("46")));

    // Une fiche d'un autre serveur, ou inconnue : introuvable.
    let unknown = uri("/encyclopedie/fiches/inconnue");
    assert_eq!(app.write(45, Method::PUT, &unknown, fixed).await.0, StatusCode::NOT_FOUND);
    assert_eq!(app.write(45, Method::DELETE, &unknown, json!({})).await.0, StatusCode::NOT_FOUND);
    let foreign = other_uri(&format!("/encyclopedie/fiches/{id}"));
    assert_eq!(app.write(45, Method::DELETE, &foreign, json!({})).await.0, StatusCode::FORBIDDEN);

    assert_eq!(app.write(45, Method::DELETE, &path, json!({})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(find(&app.get(42, &uri("/encyclopedie")).await.1, "Gilet lourd"), &Value::Null);
    assert_eq!(app.journal().await, vec!["encyclopedie.suppression", "encyclopedie.fiche", "encyclopedie.fiche"]);
}

#[tokio::test]
async fn the_scale_is_corrected_and_checked() {
    let app = App::new().await;
    let scale = json!({
        "stolenPercent": [100, 110, 125, 140, 160], "cargoPercent": [100, 105, 110, 115, 125],
        "launderingPerHour": 200_000, "decoders": [1, 3, 5], "fuses": [1, 3, 5], "decoderSeconds": 10
    });
    assert_eq!(app.write(42, Method::PUT, &uri("/encyclopedie/bareme"), scale.clone()).await.0, StatusCode::FORBIDDEN);
    let mut wrong = scale.clone();
    wrong["decoderSeconds"] = json!(0);
    assert_eq!(
        app.write(45, Method::PUT, &uri("/encyclopedie/bareme"), wrong).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let mut short = scale.clone();
    short["stolenPercent"] = json!([100, 110]);
    assert_eq!(
        app.write(45, Method::PUT, &uri("/encyclopedie/bareme"), short).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (status, saved) = app.write(45, Method::PUT, &uri("/encyclopedie/bareme"), scale).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!((saved["launderingPerHour"].as_i64(), saved["updatedBy"]["id"].as_str()), (Some(200_000), Some("45")));
    assert_eq!(app.journal().await, vec!["encyclopedie.bareme"]);
}

#[tokio::test]
async fn an_admin_outside_the_clan_corrects_nothing_in_their_name() {
    let app = App::new().await;
    app.grant_manage_guild(47);
    let (status, page) = app.get(47, &uri("/encyclopedie")).await;
    assert_eq!((status, page["canEdit"].as_bool()), (StatusCode::OK, Some(true)), "{page}");
    let troc = json!({ "kind": "troc", "name": "Gilet", "material": [] });
    assert_eq!(
        app.write(47, Method::POST, &uri("/encyclopedie/fiches"), troc).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let id = find(&page, "Drill")["id"].as_str().unwrap().to_owned();
    let path = uri(&format!("/encyclopedie/fiches/{id}"));
    assert_eq!(app.write(47, Method::DELETE, &path, json!({})).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(app.journal().await.is_empty());
}
