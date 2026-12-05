//! Tests des routes des bons plans : droits, garde membre, relecture du staff,
//! votes, retrait, journal et bornage au serveur, sur le routeur complet (voir
//! `tests_lot1`). Sans salon réglé : aucun appel à Discord.

use super::{
    tests_lot1::{App, GUILD, other_uri, uri},
    *,
};
use serde_json::{Value, json};

fn tip(title: &str) -> Value {
    json!({ "title": title, "body": "Le port rachète 20 % plus cher le soir.", "category": "argent", "link": null })
}

/// Proposition d'Elodie (42) ; renvoie son identifiant.
async fn propose(app: &App, user: u64, title: &str) -> String {
    let (status, plan) = app.write(user, Method::POST, &uri("/bons-plans"), tip(title)).await;
    assert_eq!(status, StatusCode::CREATED, "{plan}");
    plan["id"].as_str().unwrap().to_owned()
}

async fn decide(app: &App, user: u64, plan: &str, verdict: &str) -> (StatusCode, Value) {
    let body = json!({ "verdict": verdict, "reason": "  Déjà dans l'encyclopédie  " });
    app.write(user, Method::POST, &uri(&format!("/bons-plans/{plan}/decision")), body).await
}

#[tokio::test]
async fn the_tips_are_for_the_clan() {
    let app = App::new().await;
    assert_eq!(app.get(47, &uri("/bons-plans")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &other_uri("/bons-plans")).await.0, StatusCode::FORBIDDEN);
    let (status, board) = app.get(42, &uri("/bons-plans")).await;
    assert_eq!(status, StatusCode::OK, "{board}");
    assert_eq!((board["canManage"].as_bool(), board["canPropose"].as_bool()), (Some(false), Some(true)));
    assert_eq!(board["categories"].as_array().unwrap().len(), 5);
    assert_eq!(board["categories"][0]["code"], "argent");
    assert_eq!(app.get(45, &uri("/bons-plans")).await.1["canManage"], true);
    assert_eq!(app.write(47, Method::POST, &uri("/bons-plans"), tip("Revente")).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_proposal_waits_for_the_staff_before_the_clan_sees_it() {
    let app = App::new().await;
    let bad = json!({ "title": "ab", "body": "Le port rachète plus cher.", "category": "argent" });
    assert_eq!(app.write(42, Method::POST, &uri("/bons-plans"), bad).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let http =
        json!({ "title": "Revente", "body": "Le port rachète plus cher.", "category": "argent", "link": "http://x" });
    assert_eq!(app.write(42, Method::POST, &uri("/bons-plans"), http).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        app.write_without_csrf(42, Method::POST, &uri("/bons-plans"), tip("Revente")).await,
        StatusCode::FORBIDDEN
    );

    let id = propose(&app, 42, "Revente au port").await;
    // Bruno ne voit pas la proposition ; Elodie la suit ; Lina la relit.
    let (_, board) = app.get(43, &uri("/bons-plans")).await;
    assert_eq!((board["plans"].as_array().unwrap().len(), board["pending"].as_array().unwrap().len()), (0, 0));
    let (_, mine) = app.get(42, &uri("/bons-plans")).await;
    assert_eq!(
        (mine["mine"][0]["status"].as_str(), mine["mine"][0]["canWithdraw"].as_bool()),
        (Some("en_attente"), Some(true))
    );
    let (_, staff) = app.get(45, &uri("/bons-plans")).await;
    assert_eq!(
        (staff["pending"][0]["id"].as_str(), staff["pending"][0]["canReview"].as_bool()),
        (Some(id.as_str()), Some(true))
    );

    // Un Soldat ne valide pas ; Elodie, Lieutenant ou non, ne relirait pas la sienne.
    assert_eq!(decide(&app, 43, &id, "valider").await.0, StatusCode::FORBIDDEN);
    let (status, plan) = decide(&app, 45, &id, "valider").await;
    assert_eq!(status, StatusCode::OK, "{plan}");
    assert_eq!((plan["status"].as_str(), plan["reviewedBy"]["id"].as_str()), (Some("valide"), Some("45")));
    assert_eq!(plan["reviewNote"], Value::Null, "pas de motif pour une validation");
    assert_eq!(decide(&app, 46, &id, "refuser").await.0, StatusCode::CONFLICT, "plus en attente");
    assert_eq!(app.get(43, &uri("/bons-plans")).await.1["plans"][0]["id"], id.as_str());
    assert_eq!(app.journal().await, vec!["bonplan.valider"]);

    let other = propose(&app, 42, "Braquage facile").await;
    let (status, refused) = decide(&app, 46, &other, "refuser").await;
    assert_eq!((status, refused["reviewNote"].as_str()), (StatusCode::OK, Some("Déjà dans l'encyclopédie")));
    assert_eq!(app.journal().await, vec!["bonplan.refuser", "bonplan.valider"]);
    // Refusé : invisible des autres membres, même par son identifiant.
    let vote = uri(&format!("/bons-plans/{other}/vote"));
    assert_eq!(app.write(43, Method::PUT, &vote, json!({})).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_staff_does_not_validate_their_own_proposal() {
    let app = App::new().await;
    let id = propose(&app, 45, "Revente au port").await;
    let (status, body) = decide(&app, 45, &id, "valider").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(app.get(45, &uri("/bons-plans")).await.1["pending"][0]["canReview"], false);
    assert_eq!(decide(&app, 46, &id, "valider").await.0, StatusCode::OK);
}

#[tokio::test]
async fn members_vote_once_for_the_tips_of_others() {
    let app = App::new().await;
    let id = propose(&app, 42, "Revente au port").await;
    let vote = uri(&format!("/bons-plans/{id}/vote"));
    assert_eq!(app.write(43, Method::PUT, &vote, json!({})).await.0, StatusCode::NOT_FOUND, "pas encore validé");
    decide(&app, 45, &id, "valider").await;
    assert_eq!(app.write(42, Method::PUT, &vote, json!({})).await.0, StatusCode::FORBIDDEN, "pas pour soi");
    let (status, plan) = app.write(43, Method::PUT, &vote, json!({})).await;
    assert_eq!((status, plan["votes"].as_i64(), plan["voted"].as_bool()), (StatusCode::OK, Some(1), Some(true)));
    app.write(44, Method::PUT, &vote, json!({})).await;
    let (_, plan) = app.write(43, Method::PUT, &vote, json!({})).await;
    assert_eq!((plan["votes"].as_i64(), plan["voted"].as_bool()), (Some(1), Some(false)), "second clic : vote retiré");
    // Un autre serveur ne touche pas à ce bon plan.
    let elsewhere = other_uri(&format!("/bons-plans/{id}/vote"));
    assert_eq!(app.write(43, Method::PUT, &elsewhere, json!({})).await.0, StatusCode::FORBIDDEN);
    assert!(app.journal().await.iter().all(|code| code != "bonplan.vote"), "un vote n'est pas journalisé");
}

#[tokio::test]
async fn the_author_withdraws_a_proposal_and_the_staff_a_validated_tip() {
    let app = App::new().await;
    let waiting = propose(&app, 42, "Revente au port").await;
    let path = |id: &str| uri(&format!("/bons-plans/{id}"));
    assert_eq!(app.write(43, Method::DELETE, &path(&waiting), json!({})).await.0, StatusCode::NOT_FOUND);
    assert_eq!(app.write(45, Method::DELETE, &path(&waiting), json!({})).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write(42, Method::DELETE, &path(&waiting), json!({})).await.0, StatusCode::NO_CONTENT);
    assert!(app.get(42, &uri("/bons-plans")).await.1["mine"].as_array().unwrap().is_empty());
    assert!(app.journal().await.is_empty(), "retirer sa proposition n'est pas une action du staff");

    let online = propose(&app, 42, "Braquage facile").await;
    decide(&app, 45, &online, "valider").await;
    assert_eq!(app.write(42, Method::DELETE, &path(&online), json!({})).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write(46, Method::DELETE, &path(&online), json!({})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(app.write(46, Method::DELETE, &path(&online), json!({})).await.0, StatusCode::CONFLICT);
    assert!(app.get(43, &uri("/bons-plans")).await.1["plans"].as_array().unwrap().is_empty());
    assert_eq!(app.get(42, &uri("/bons-plans")).await.1["mine"][0]["status"], "retire");
    assert_eq!(app.journal().await, vec!["bonplan.retirer", "bonplan.valider"]);
}

#[tokio::test]
async fn a_member_keeps_five_proposals_waiting() {
    let app = App::new().await;
    for n in 0..5 {
        propose(&app, 42, &format!("Bon plan {n}")).await;
    }
    let (status, body) = app.write(42, Method::POST, &uri("/bons-plans"), tip("Le sixième")).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
}

#[tokio::test]
async fn an_admin_outside_the_clan_reads_but_acts_in_nobody_s_name() {
    let app = App::new().await;
    let id = propose(&app, 42, "Revente au port").await;
    app.grant_manage_guild(47);
    let (status, board) = app.get(47, &uri("/bons-plans")).await;
    assert_eq!(status, StatusCode::OK, "{board}");
    assert_eq!((board["canManage"].as_bool(), board["canPropose"].as_bool()), (Some(true), Some(false)));
    assert_eq!(board["pending"][0]["canReview"], false);
    assert_eq!(decide(&app, 47, &id, "valider").await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        app.write(47, Method::POST, &uri("/bons-plans"), tip("Revente")).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert!(app.journal().await.is_empty());
}

#[tokio::test]
async fn nothing_is_published_in_the_name_of_someone_who_left_the_clan() {
    let app = App::new().await;
    // Proposition d'une personne qui a perdu son rang depuis (47 : sur le serveur, sans rang).
    let draft =
        crate::modules::bonsplans::parse_draft("Revente", "Le port rachète plus cher.", "argent", None).unwrap();
    let plan = crate::modules::bonsplans::service::create(app.db(), &GUILD.to_string(), &draft, "47", DbTime::now())
        .await
        .unwrap();
    let (status, body) = decide(&app, 45, &plan.id, "valider").await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(decide(&app, 45, &plan.id, "refuser").await.0, StatusCode::OK, "refuser reste possible");
}
