//! Tests des routes des sanctions : droits (niveau ou rôle Modo), garde membre,
//! journal, levée et bornage au serveur, sur le routeur complet (voir
//! `tests_lot1`). Toujours sans message privé : aucun appel à Discord.

use super::{
    tests_lot1::{App, GUILD, OTHER_GUILD, other_uri, uri},
    *,
};
use crate::modules::sanctions::{
    Kind,
    service::{self as sanctions, NewSanction, Person},
};
use serde_json::{Value, json};

/// Rôle Modo des tests.
const MODO: u64 = 800;

/// Règle le rôle Modo du serveur et le donne à `users` (en plus de leurs rôles).
fn grant_modo(app: &App, users: &[(u64, &str, &[u64])]) {
    use twilight_model::gateway::payload::incoming::{MemberUpdate, RoleCreate};
    let role = json!({
        "id": MODO.to_string(), "name": "Modo", "color": 0, "hoist": false, "managed": false, "mentionable": false,
        "permissions": "0", "position": 1, "flags": 0,
        "colors": { "primary_color": 0, "secondary_color": null, "tertiary_color": null }
    });
    app.ctx.cache.update(&RoleCreate { guild_id: Id::new(GUILD), role: serde_json::from_value(role).unwrap() });
    for (user, name, roles) in users {
        let mut ids: Vec<String> = roles.iter().map(u64::to_string).collect();
        ids.push(MODO.to_string());
        let member = json!({
            "guild_id": GUILD.to_string(),
            "user": { "id": user.to_string(), "username": name, "global_name": name, "avatar": null, "discriminator": "0" },
            "roles": ids, "joined_at": "2026-01-01T00:00:00.000000+00:00", "deaf": false, "mute": false, "flags": 0
        });
        app.ctx.cache.update(&serde_json::from_value::<MemberUpdate>(member).unwrap());
    }
}

async fn set_modo_role(app: &App) {
    sanctions::set_modo_role(app.db(), &GUILD.to_string(), Some(&MODO.to_string()), DbTime::now()).await.unwrap();
}

async fn create(app: &App, user: u64, body: Value) -> (StatusCode, Value) {
    app.write(user, Method::POST, &uri("/sanctions"), body).await
}

fn warning(target: &str, reason: &str) -> Value {
    json!({ "userId": target, "kind": "avertissement", "reason": reason, "notify": false })
}

#[tokio::test]
async fn the_history_is_for_the_staff_and_the_modo_of_the_clan() {
    let app = App::new().await;
    // Soldat et Lieutenant : refusés (Leads par défaut) ; autre serveur : refusé.
    assert_eq!(app.get(42, &uri("/sanctions")).await.0, StatusCode::FORBIDDEN);
    let (status, body) = app.get(45, &uri("/sanctions")).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert!(body["error"].as_str().unwrap().contains("réservé aux leads"), "{body}");
    assert_eq!(app.get(46, &other_uri("/sanctions")).await.0, StatusCode::FORBIDDEN);
    let (status, board) = app.get(46, &uri("/sanctions")).await;
    assert_eq!(status, StatusCode::OK, "{board}");
    assert_eq!((board["canManage"].as_bool(), board["sanctions"].clone()), (Some(true), json!([])));
    // Qui peut être sanctionné : le clan, sans soi-même ni le visiteur sans rang.
    let ids: Vec<&str> = board["candidates"].as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["43", "44", "42", "45"], "par nom : Bruno, Chloé, Elodie, Lina");

    // Rôle Modo : ouvre les sanctions à Chloé (Soldat), pas au visiteur hors du clan.
    set_modo_role(&app).await;
    grant_modo(&app, &[(44, "Chloé", &[100]), (47, "Visiteur", &[])]);
    let (status, board) = app.get(44, &uri("/sanctions")).await;
    assert_eq!((status, board["canManage"].as_bool()), (StatusCode::OK, Some(true)), "{board}");
    assert_eq!(app.get(47, &uri("/sanctions")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &uri("/sanctions")).await.0, StatusCode::FORBIDDEN, "sans le rôle Modo");
}

#[tokio::test]
async fn a_warning_and_a_note_are_recorded_with_the_journal() {
    let app = App::new().await;
    let (status, saved) = create(&app, 46, warning("42", "  Insultes en vocal  ")).await;
    assert_eq!(status, StatusCode::CREATED, "{saved}");
    assert_eq!((saved["kind"].as_str(), saved["reason"].as_str()), (Some("avertissement"), Some("Insultes en vocal")));
    assert_eq!((saved["member"]["name"].as_str(), saved["author"]["id"].as_str()), (Some("Elodie"), Some("46")));
    assert_eq!((saved["notified"].clone(), saved["canLift"].as_bool()), (Value::Null, Some(true)), "{saved}");
    assert_eq!(saved["liftedAt"], Value::Null);
    // Une note ne prévient jamais le membre, même si on le demande.
    let note = json!({ "userId": "42", "kind": "note", "reason": "Absent sans prévenir", "notify": true });
    let (status, saved) = create(&app, 46, note).await;
    assert_eq!((status, saved["notified"].clone()), (StatusCode::CREATED, Value::Null), "{saved}");

    // Refus : sans droit, motif vide ou trop long, soi-même, hors du clan, identifiant invalide, sans CSRF.
    assert_eq!(create(&app, 42, warning("43", "Spam")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(create(&app, 46, warning("42", "   ")).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(create(&app, 46, warning("42", &"x".repeat(1001))).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, body) = create(&app, 46, warning("46", "Test")).await;
    assert_eq!(
        (status, body["error"].as_str()),
        (StatusCode::UNPROCESSABLE_ENTITY, Some(crate::modules::sanctions::SELF_SANCTION))
    );
    let (status, body) = create(&app, 46, warning("47", "Spam")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["error"].as_str().unwrap().contains("n'a pas le rôle membre"), "{body}");
    assert_eq!(create(&app, 46, warning("abc", "Spam")).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        app.write_without_csrf(46, Method::POST, &uri("/sanctions"), warning("42", "Spam")).await,
        StatusCode::FORBIDDEN
    );

    let (_, board) = app.get(46, &uri("/sanctions?membre=42")).await;
    assert_eq!(board["sanctions"].as_array().unwrap().len(), 2, "{board}");
    assert_eq!(board["sanctions"][0]["kind"], "note", "plus récente d'abord");
    assert_eq!(
        board["members"],
        json!([{
            "member": board["members"][0]["member"].clone(),
            "activeWarnings": 1, "notes": 1, "lifted": 0, "lastAt": board["members"][0]["lastAt"].clone()
        }])
    );
    assert_eq!(board["members"][0]["member"]["id"], "42");
    assert_eq!(app.get(46, &uri("/sanctions?membre=43")).await.1["sanctions"], json!([]));
    assert_eq!(app.journal().await, vec!["sanction.note", "sanction.warn"]);
}

#[tokio::test]
async fn an_admin_outside_the_clan_reads_but_records_nothing_in_their_name() {
    let app = App::new().await;
    app.grant_manage_guild(47);
    let (status, board) = app.get(47, &uri("/sanctions")).await;
    // Il lit, mais rien ne lui propose d'enregistrer : ni bouton, ni levée, ni liste de membres.
    assert_eq!((status, board["canManage"].as_bool()), (StatusCode::OK, Some(false)), "{board}");
    assert_eq!(board["candidates"], json!([]));
    assert_eq!(create(&app, 47, warning("42", "Spam")).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(app.journal().await.is_empty());
}

#[tokio::test]
async fn a_sanction_is_lifted_once_never_by_its_target_and_stays_in_the_history() {
    let app = App::new().await;
    set_modo_role(&app).await;
    grant_modo(&app, &[(44, "Chloé", &[100])]);
    // Chloé (Modo) avertit Elodie ; Marc (Lead) lève.
    let (_, saved) = create(&app, 44, warning("42", "Spam")).await;
    let id = saved["id"].as_str().unwrap().to_owned();
    let path = uri(&format!("/sanctions/{id}/levee"));
    assert_eq!(app.write(42, Method::POST, &path, json!({})).await.0, StatusCode::FORBIDDEN, "sans droit");
    let long = json!({ "reason": "x".repeat(501) });
    assert_eq!(app.write(46, Method::POST, &path, long).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, lifted) = app.write(46, Method::POST, &path, json!({ "reason": " Erreur de personne " })).await;
    assert_eq!(status, StatusCode::OK, "{lifted}");
    assert_eq!(
        (lifted["liftedBy"]["id"].as_str(), lifted["liftReason"].as_str()),
        (Some("46"), Some("Erreur de personne"))
    );
    assert_eq!(lifted["canLift"], false);
    assert_eq!(app.write(44, Method::POST, &path, json!({})).await.0, StatusCode::CONFLICT, "déjà levée");
    assert_eq!(
        app.write(46, Method::POST, &uri("/sanctions/inconnue/levee"), json!({})).await.0,
        StatusCode::NOT_FOUND
    );

    // Marc avertit Chloé : elle ne lève pas une sanction qui la vise.
    let (_, saved) = create(&app, 46, warning("44", "Abus de mentions")).await;
    let path = uri(&format!("/sanctions/{}/levee", saved["id"].as_str().unwrap()));
    assert_eq!(app.get(44, &uri("/sanctions")).await.1["sanctions"][0]["canLift"], false);
    let (status, body) = app.write(44, Method::POST, &path, json!({})).await;
    assert_eq!((status, body["error"].as_str()), (StatusCode::FORBIDDEN, Some(crate::modules::sanctions::SELF_LIFT)));

    let (_, board) = app.get(46, &uri("/sanctions?membre=42")).await;
    assert!(board["sanctions"][0]["liftedAt"].is_string(), "levée, pas effacée");
    assert_eq!(board["members"][0]["lifted"], 1);
    assert_eq!(app.journal().await, vec!["sanction.warn", "sanction.lift", "sanction.warn"]);
}

#[tokio::test]
async fn sanctions_of_another_server_stay_out_of_reach() {
    let app = App::new().await;
    let elsewhere = NewSanction {
        target: Person { id: "42", name: "Elodie" },
        kind: Kind::Warning,
        reason: "Ailleurs",
        author: Person { id: "9", name: "Autre" },
    };
    let foreign = sanctions::create(app.db(), &OTHER_GUILD.to_string(), &elsewhere, DbTime::now()).await.unwrap();
    assert_eq!(app.get(46, &uri("/sanctions?membre=42")).await.1["sanctions"], json!([]));
    let path = uri(&format!("/sanctions/{}/levee", foreign.id));
    assert_eq!(app.write(46, Method::POST, &path, json!({})).await.0, StatusCode::NOT_FOUND);
    assert!(
        sanctions::get(app.db(), &OTHER_GUILD.to_string(), &foreign.id).await.unwrap().unwrap().lifted_at.is_none()
    );
}
