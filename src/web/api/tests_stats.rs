//! Tests des routes des classements : droits, membres actuels seulement,
//! déclaration des années de prison (garde membre, staff, journal) et bornage
//! au serveur, sur le routeur complet (voir `tests_lot1`).

use super::{
    tests_lot1::{App, GUILD, other_uri, uri},
    *,
};
use serde_json::{Value, json};

/// Ligne d'un classement : (identifiant, valeur).
fn board(stats: &Value, category: &str) -> Vec<(String, i64)> {
    let boards = stats["boards"].as_array().unwrap();
    let found = boards.iter().find(|b| b["category"] == category).expect("catégorie présente");
    found["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| (line["member"]["id"].as_str().unwrap().to_owned(), line["value"].as_i64().unwrap()))
        .collect()
}

/// Session de jeu terminée, d'une heure, il y a deux heures.
async fn played_an_hour(app: &App, user: u64) {
    let end = DbTime(DbTime::now().0 - jiff::SignedDuration::from_hours(2));
    let start = DbTime(end.0 - jiff::SignedDuration::from_hours(1));
    sqlx::query(
        r#"INSERT INTO "PlaySession" ("guildId", "userId", "startedAt", "lastSeenAt", "endedAt") VALUES (?, ?, ?, ?, ?)"#,
    )
    .bind(GUILD.to_string())
    .bind(user.to_string())
    .bind(start)
    .bind(end)
    .bind(end)
    .execute(app.db())
    .await
    .unwrap();
}

async fn declare(app: &App, user: u64, body: Value) -> (StatusCode, Value) {
    app.write(user, Method::PUT, &uri("/stats/prison"), body).await
}

#[tokio::test]
async fn the_rankings_are_for_the_clan() {
    let app = App::new().await;
    assert_eq!(app.get(47, &uri("/stats")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &other_uri("/stats")).await.0, StatusCode::FORBIDDEN);
    let (status, stats) = app.get(42, &uri("/stats")).await;
    assert_eq!(status, StatusCode::OK, "{stats}");
    assert_eq!(stats["cycleId"], Value::Null, "aucun cycle : tous les temps");
    assert_eq!(stats["label"], "Tous les temps");
    assert_eq!(stats["jail"], Value::Null);
    assert_eq!(stats["canManage"], false);
    assert_eq!(stats["clanMembers"], json!([]), "la liste du clan sert au staff seulement");
    let (_, staff) = app.get(45, &uri("/stats")).await;
    assert_eq!(staff["canManage"], true);
    let names: Vec<&str> =
        staff["clanMembers"].as_array().unwrap().iter().map(|m| m["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Bruno", "Chloé", "Elodie", "Lina", "Marc"], "par nom, sans le visiteur");
    let categories: Vec<&str> =
        stats["boards"].as_array().unwrap().iter().map(|b| b["category"].as_str().unwrap()).collect();
    assert_eq!(categories, ["temps_de_jeu", "assiduite", "defenses", "reactivite", "prison", "temps_steam"]);
}

#[tokio::test]
async fn the_steam_total_ranks_the_clan_on_every_period_without_an_award() {
    use crate::modules::steam::{api::Owned, playtime};
    let app = App::new().await;
    let cycle = app.cycle("EU-0 1810").await;
    let gid = GUILD.to_string();
    for (user, total) in [(42, 600), (43, 1234), (47, 9000)] {
        app.link(user).await;
        let played = Owned::Played { total_minutes: total, recent_minutes: 0 };
        let steam_id =
            crate::modules::steam::service::link_of(app.db(), &gid, &user.to_string()).await.unwrap().unwrap().steam_id;
        playtime::record(app.db(), &gid, &user.to_string(), &steam_id, played, DbTime::now()).await.unwrap();
    }
    let (status, stats) = app.get(42, &uri("/stats")).await;
    assert_eq!(status, StatusCode::OK, "{stats}");
    assert_eq!(stats["cycleId"], cycle.as_str());
    // Le visiteur (47) n'est pas du clan : pas classé, même avec le plus gros total.
    assert_eq!(board(&stats, "temps_steam"), [("43".to_owned(), 1234 * 60), ("42".to_owned(), 600 * 60)]);
    let steam = stats["boards"].as_array().unwrap().iter().find(|b| b["category"] == "temps_steam").unwrap();
    assert_eq!(
        (steam["label"].as_str(), steam["lines"][0]["display"].as_str()),
        (Some("Temps total Steam"), Some("20 h 34 min"))
    );
    assert_eq!(stats["awards"], json!([]), "pas de distinction pour le temps relevé sur Steam");
    let (_, ever) = app.get(42, &uri("/stats?cycle=tout")).await;
    assert_eq!(board(&ever, "temps_steam").len(), 2);
}

#[tokio::test]
async fn only_current_members_of_the_clan_are_ranked() {
    let app = App::new().await;
    let cycle = app.cycle("EU-0 1810").await;
    played_an_hour(&app, 42).await;
    // Le visiteur (47) n'a pas de rang : son temps ne paraît pas.
    played_an_hour(&app, 47).await;
    let (status, stats) = app.get(43, &uri("/stats")).await;
    assert_eq!(status, StatusCode::OK, "{stats}");
    assert_eq!(stats["cycleId"], cycle.as_str(), "le cycle en cours par défaut");
    assert_eq!(stats["cycles"][0]["active"], true);
    assert_eq!(board(&stats, "temps_de_jeu"), [("42".to_owned(), 3600)]);
    let line = &stats["boards"][0]["lines"][0];
    assert_eq!((line["rank"].as_i64(), line["display"].as_str()), (Some(1), Some("1 h 00 min")));
    assert_eq!(line["member"]["name"], "Elodie");
    assert_eq!(stats["jail"], json!({ "cycleId": cycle, "years": null, "open": true }));

    let (_, ever) = app.get(43, &uri("/stats?cycle=tout")).await;
    assert_eq!((ever["cycleId"].clone(), board(&ever, "temps_de_jeu").len()), (Value::Null, 1));
    assert_eq!(app.get(43, &uri("/stats?cycle=inconnu")).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_member_declares_jail_years_and_the_staff_corrects() {
    let app = App::new().await;
    let cycle = app.cycle("EU-0 1810").await;
    let mine = json!({ "cycleId": cycle, "years": 40 });
    assert_eq!(
        app.write_without_csrf(42, Method::PUT, &uri("/stats/prison"), mine.clone()).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(declare(&app, 47, mine.clone()).await.0, StatusCode::FORBIDDEN, "pas de rang, pas de droit");
    let (status, too_many) = declare(&app, 42, json!({ "cycleId": cycle, "years": 41 })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{too_many}");
    assert_eq!(declare(&app, 42, json!({ "cycleId": "inconnu", "years": 4 })).await.0, StatusCode::NOT_FOUND);

    let (status, saved) = declare(&app, 42, mine).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved, json!({ "cycleId": cycle, "userId": "42", "years": 40 }));
    let (_, stats) = app.get(42, &uri("/stats")).await;
    assert_eq!(board(&stats, "prison"), [("42".to_owned(), 40)]);
    assert_eq!(stats["jail"]["years"], 40);
    assert_eq!(stats["awards"][0]["title"], "Taulard");

    // Pour un autre : le staff seulement, et jamais pour quelqu'un hors du clan.
    let other = json!({ "cycleId": cycle, "years": 12, "userId": "43" });
    assert_eq!(declare(&app, 42, other.clone()).await.0, StatusCode::FORBIDDEN);
    let (status, fixed) = declare(&app, 45, other).await;
    assert_eq!((status, fixed["userId"].as_str()), (StatusCode::OK, Some("43")), "{fixed}");
    let outsider = json!({ "cycleId": cycle, "years": 12, "userId": "47" });
    assert_eq!(declare(&app, 45, outsider).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    // 0 efface.
    let (_, erased) = declare(&app, 42, json!({ "cycleId": cycle, "years": 0 })).await;
    assert_eq!(erased["years"], 0);
    assert_eq!(app.journal().await, vec!["stats.prison", "stats.prison", "stats.prison"]);
}

#[tokio::test]
async fn a_cycle_of_another_server_is_out_of_reach() {
    let app = App::new().await;
    let cycle = app.cycle("EU-0 1810").await;
    // Le même cycle, demandé via un autre serveur : refusé avant d'être lu.
    assert_eq!(app.get(42, &other_uri(&format!("/stats?cycle={cycle}"))).await.0, StatusCode::FORBIDDEN);
    let body = json!({ "cycleId": cycle, "years": 4 });
    assert_eq!(app.write(42, Method::PUT, &other_uri("/stats/prison"), body).await.0, StatusCode::FORBIDDEN);
    // Un cycle ouvert par un autre serveur n'est pas trouvé ici.
    let foreign = crate::modules::cycle::service::NewCycle {
        guild: "11",
        server_id: "EU-0 9999",
        server_name: None,
        opened_at: DbTime::now(),
        wipe_at: crate::modules::cycle::wipe_after(DbTime::now()),
        source: crate::modules::cycle::service::WipeSource::Computed,
        by: "1",
    };
    let crate::modules::cycle::service::Opened::New(foreign) =
        crate::modules::cycle::service::open(app.db(), foreign, DbTime::now()).await.unwrap()
    else {
        panic!("cycle non ouvert");
    };
    assert_eq!(app.get(42, &uri(&format!("/stats?cycle={}", foreign.id))).await.0, StatusCode::NOT_FOUND);
    let body = json!({ "cycleId": foreign.id, "years": 4 });
    assert_eq!(declare(&app, 42, body).await.0, StatusCode::NOT_FOUND);
}
