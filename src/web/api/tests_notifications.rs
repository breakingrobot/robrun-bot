//! Tests des routes des notifications personnelles : droits, garde membre,
//! types imposés, heures de silence, défauts du staff et journal, bornage au
//! serveur, sur le routeur complet (voir `tests_lot1`).

use super::{
    tests_lot1::{App, GUILD, OTHER_GUILD, other_uri, uri},
    *,
};
use crate::modules::notifications::{Delivery, Kind, service as notifications};
use serde_json::{Value, json};

/// Réglage d'un type dans la réponse.
fn kind<'a>(settings: &'a Value, code: &str) -> &'a Value {
    settings["kinds"].as_array().unwrap().iter().find(|k| k["kind"] == code).unwrap()
}

#[tokio::test]
async fn the_settings_are_for_the_clan_and_list_every_kind() {
    let app = App::new().await;
    assert_eq!(app.get(47, &uri("/notifications")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(42, &other_uri("/notifications")).await.0, StatusCode::FORBIDDEN);
    let (status, settings) = app.get(42, &uri("/notifications")).await;
    assert_eq!(status, StatusCode::OK, "{settings}");
    assert_eq!(settings["kinds"].as_array().unwrap().len(), Kind::shown().count());
    assert_eq!(
        kind(&settings, "raid"),
        &json!({
            "kind": "raid", "label": "Alerte raid (défenseurs en jeu)", "description": Kind::RaidAlert.description(),
            "imposed": false, "choice": null, "staffDefault": null, "factoryDefault": "dm", "effective": "dm"
        })
    );
    assert_eq!(kind(&settings, "rappel_op")["imposed"], true);
    assert_eq!(kind(&settings, "rappel_wipe")["effective"], "off");
    assert_eq!((settings["quiet"].clone(), settings["canEditDefaults"].clone()), (Value::Null, json!(false)));
    assert_eq!(settings["canAdjust"], true);
    assert_eq!(app.get(46, &uri("/notifications")).await.1["canEditDefaults"], true, "un lead fixe les défauts");
}

#[tokio::test]
async fn a_member_sets_each_kind_and_quiet_hours_in_their_own_name() {
    let app = App::new().await;
    let raid = uri("/notifications/types/raid");
    let (status, settings) = app.write(42, Method::PUT, &raid, json!({ "delivery": "mention" })).await;
    assert_eq!(status, StatusCode::OK, "{settings}");
    assert_eq!(
        (kind(&settings, "raid")["choice"].clone(), kind(&settings, "raid")["effective"].clone()),
        (json!("mention"), json!("mention"))
    );
    assert_eq!(
        app.write_without_csrf(42, Method::PUT, &raid, json!({ "delivery": "off" })).await,
        StatusCode::FORBIDDEN
    );
    // Les rappels d'op sont imposés ; un type inconnu n'existe pas.
    let (status, body) =
        app.write(42, Method::PUT, &uri("/notifications/types/rappel_op"), json!({ "delivery": "off" })).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(body["error"].as_str().unwrap().contains("imposés"), "{body}");
    assert_eq!(
        app.write(42, Method::PUT, &uri("/notifications/types/sms"), json!({ "delivery": "off" })).await.0,
        StatusCode::NOT_FOUND
    );
    // Retour au défaut.
    let (_, settings) = app.write(42, Method::PUT, &raid, json!({ "delivery": null })).await;
    assert_eq!(kind(&settings, "raid")["choice"], Value::Null);

    let silence = uri("/notifications/silence");
    let (status, body) = app.write(42, Method::PUT, &silence, json!({ "start": "23:00", "end": "25:00" })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let (status, settings) = app.write(42, Method::PUT, &silence, json!({ "start": "23h00", "end": "7:30" })).await;
    assert_eq!((status, settings["quiet"].clone()), (StatusCode::OK, json!({ "start": "23:00", "end": "07:30" })));
    let (status, settings) = app.write(42, Method::DELETE, &silence, json!({})).await;
    assert_eq!((status, settings["quiet"].clone()), (StatusCode::OK, Value::Null));
    // Réglages personnels : pas de journal du staff.
    assert!(app.journal().await.is_empty());

    // Un admin hors du clan voit la page, mais rien n'est enregistré en son nom.
    app.grant_manage_guild(47);
    let (status, settings) = app.get(47, &uri("/notifications")).await;
    assert_eq!((status, settings["canAdjust"].clone()), (StatusCode::OK, json!(false)), "{settings}");
    assert_eq!(
        app.write(47, Method::PUT, &raid, json!({ "delivery": "off" })).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let quiet = json!({ "start": "23:00", "end": "07:00" });
    assert_eq!(app.write(47, Method::PUT, &silence, quiet).await.0, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn the_staff_sets_server_defaults_with_the_journal() {
    let app = App::new().await;
    let path = uri("/notifications/defauts/equipe_en_jeu");
    assert_eq!(app.write(45, Method::PUT, &path, json!({ "delivery": "off" })).await.0, StatusCode::FORBIDDEN);
    let (status, settings) = app.write(46, Method::PUT, &path, json!({ "delivery": "off" })).await;
    assert_eq!(status, StatusCode::OK, "{settings}");
    assert_eq!(kind(&settings, "equipe_en_jeu")["staffDefault"], "off");
    assert_eq!(app.journal().await, vec!["notifications.default"]);
    let imposed = uri("/notifications/defauts/rappel_op");
    assert_eq!(app.write(46, Method::PUT, &imposed, json!({ "delivery": "off" })).await.0, StatusCode::CONFLICT);

    // Le défaut s'applique à qui n'a rien choisi, pas à qui a choisi.
    let (_, elodie) = app.get(42, &uri("/notifications")).await;
    assert_eq!(kind(&elodie, "equipe_en_jeu")["effective"], "off");
    app.write(43, Method::PUT, &uri("/notifications/types/equipe_en_jeu"), json!({ "delivery": "dm" })).await;
    assert_eq!(kind(&app.get(43, &uri("/notifications")).await.1, "equipe_en_jeu")["effective"], "dm");

    // Bornage : un défaut ou un choix d'un autre serveur ne déborde pas ici.
    let other = OTHER_GUILD.to_string();
    let now = DbTime::now();
    notifications::set_default(app.db(), &other, Kind::RaidAlert, Some(Delivery::Off), "46", now).await.unwrap();
    notifications::set_choice(app.db(), &other, "42", Kind::CycleReminder, Some(Delivery::Dm), now).await.unwrap();
    let (_, elodie) = app.get(42, &uri("/notifications")).await;
    assert_eq!(
        (kind(&elodie, "raid")["staffDefault"].clone(), kind(&elodie, "rappel_wipe")["choice"].clone()),
        (Value::Null, Value::Null)
    );
    assert!(notifications::rules(app.db(), &GUILD.to_string(), Kind::RaidAlert).await.unwrap().default.is_none());

    // Retour au défaut d'usine.
    let (_, settings) = app.write(46, Method::PUT, &path, json!({ "delivery": null })).await;
    assert_eq!(kind(&settings, "equipe_en_jeu")["staffDefault"], Value::Null);
    assert_eq!(app.journal().await.len(), 2);
}
