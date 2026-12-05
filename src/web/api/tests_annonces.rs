//! Tests des routes des annonces : droits, garde membre, journal et bornage au
//! serveur, sur le routeur complet (voir `tests_lot1`). Les annonces sont
//! posées en base : aucun appel à Steam ni à Discord.

use super::{
    tests_lot1::{App, GUILD, OTHER_GUILD, other_uri, uri},
    *,
};
use crate::modules::annonces::{service, source::Item};
use serde_json::{Value, json};

fn item(gid: &str, title: &str, published_at: DbTime) -> Item {
    Item {
        gid: gid.to_owned(),
        title: title.to_owned(),
        url: format!("https://store.steampowered.com/news/app/4262460/view/{gid}"),
        author: "Kefir".to_owned(),
        contents: "[h2]Fixes[/h2][list][*][b]Crash[/b] corrigé[/list]".to_owned(),
        published_at,
    }
}

/// Deux annonces sur le serveur des tests (une récente, une ancienne), une sur l'autre serveur.
async fn seed(app: &App) -> (String, String) {
    let now = DbTime::now();
    let old = DbTime(now.0 - jiff::SignedDuration::from_hours(24 * 30));
    let items = [item("2", "Patch 0.3.2", now), item("1", "Early Access", old)];
    service::record(app.db(), &GUILD.to_string(), &items, now, now).await.unwrap();
    service::record(app.db(), &OTHER_GUILD.to_string(), &items[..1], now, now).await.unwrap();
    let mine = service::list(app.db(), &GUILD.to_string(), 1).await.unwrap()[0].id.clone();
    let other = service::list(app.db(), &OTHER_GUILD.to_string(), 1).await.unwrap()[0].id.clone();
    (mine, other)
}

async fn summarize(app: &App, user: u64, id: &str, summary: &str) -> (StatusCode, Value) {
    app.write(user, Method::PUT, &uri(&format!("/annonces/{id}/resume")), json!({ "summary": summary })).await
}

#[tokio::test]
async fn the_announcements_are_for_the_clan() {
    let app = App::new().await;
    assert_eq!(app.get(47, &uri("/annonces")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &other_uri("/annonces")).await.0, StatusCode::FORBIDDEN);
    let (status, board) = app.get(42, &uri("/annonces")).await;
    assert_eq!(status, StatusCode::OK, "{board}");
    assert_eq!(board, json!({ "items": [], "canManage": false, "channelConfigured": false }));

    seed(&app).await;
    let (_, board) = app.get(42, &uri("/annonces")).await;
    let items = board["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "rien de l'autre serveur : {board}");
    let latest = &items[0];
    assert_eq!((latest["title"].as_str(), latest["status"].as_str()), (Some("Patch 0.3.2"), Some("a_publier")));
    assert_eq!(items[1]["status"], "historique");
    assert_eq!(latest["messageUrl"], Value::Null);
    let html = latest["bodyHtml"].as_str().unwrap();
    assert!(html.contains("<strong>Crash</strong>"), "{html}");
    assert_eq!(app.get(46, &uri("/annonces")).await.1["canManage"], true, "un Lead résume");
    assert_eq!(app.get(45, &uri("/annonces")).await.1["canManage"], false, "un Lieutenant, non");
}

#[tokio::test]
async fn a_lead_writes_and_removes_a_summary_with_the_journal() {
    let app = App::new().await;
    let (id, other) = seed(&app).await;
    assert_eq!(summarize(&app, 45, &id, "Résumé").await.0, StatusCode::FORBIDDEN);
    let path = uri(&format!("/annonces/{id}/resume"));
    let body = json!({ "summary": "Résumé" });
    assert_eq!(app.write_without_csrf(46, Method::PUT, &path, body).await, StatusCode::FORBIDDEN);
    assert_eq!(summarize(&app, 46, &"x".repeat(1001), "Résumé").await.0, StatusCode::NOT_FOUND);
    assert_eq!(summarize(&app, 46, &id, &"x".repeat(1001)).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    // L'annonce d'un autre serveur n'existe pas ici.
    assert_eq!(summarize(&app, 46, &other, "Résumé").await.0, StatusCode::NOT_FOUND);

    let (status, saved) = summarize(&app, 46, &id, "  Raids rééquilibrés, tourelles corrigées.  ").await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["summary"], "Raids rééquilibrés, tourelles corrigées.");
    assert_eq!(saved["summaryBy"]["id"], "46");
    assert!(saved["summaryAt"].is_string());
    let (status, cleared) = summarize(&app, 46, &id, "   ").await;
    assert_eq!((status, &cleared["summary"], &cleared["summaryBy"]), (StatusCode::OK, &Value::Null, &Value::Null));
    assert_eq!(app.journal().await, vec!["annonces.resume", "annonces.resume"]);
    let untouched = service::get(app.db(), &OTHER_GUILD.to_string(), &other).await.unwrap().unwrap();
    assert_eq!(untouched.summary, None);
}

#[tokio::test]
async fn an_admin_outside_the_clan_writes_no_summary_in_their_name() {
    let app = App::new().await;
    let (id, _) = seed(&app).await;
    app.grant_manage_guild(47);
    let (status, board) = app.get(47, &uri("/annonces")).await;
    assert_eq!((status, board["canManage"].as_bool()), (StatusCode::OK, Some(false)), "{board}");
    assert_eq!(summarize(&app, 47, &id, "Résumé").await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(app.journal().await.is_empty());
}
