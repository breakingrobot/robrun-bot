//! Tests des panneaux d'information : réglages réservés à `infos.regler`
//! (admins par défaut) du clan, saisie vérifiée, journal, acceptations du
//! règlement visibles du staff, bornés au serveur (voir `tests_lot1`).

use super::{
    tests_lot1::{App, GUILD, OTHER_GUILD, other_uri, uri},
    *,
};
use crate::modules::infos::{Kind, service as infos};
use axum::body::Body;
use serde_json::{Value, json};

fn texts(title: &str) -> Value {
    json!({ "title": title, "body": "1. Respect.\n2. Pas de triche.", "imageUrl": "", "footer": "", "open": true })
}

#[tokio::test]
async fn only_admins_of_the_clan_edit_the_panels_with_the_journal() {
    let app = App::new().await;
    // Lead sans « Gérer le serveur », visiteur, anonyme : refusés.
    assert_eq!(app.get(46, &uri("/infos")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.write(46, Method::PUT, &uri("/infos/reglement"), texts("Règles")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(app.get(47, &uri("/infos")).await.0, StatusCode::FORBIDDEN);
    let anonymous = axum::http::Request::get(uri("/infos")).body(Body::empty()).unwrap();
    assert_eq!(app.send(anonymous).await.0, StatusCode::UNAUTHORIZED);
    app.grant_manage_guild(46);
    assert_eq!(app.get(46, &other_uri("/infos")).await.0, StatusCode::FORBIDDEN);

    // Jamais réglés : les trois panneaux avec leurs textes par défaut, sans salon.
    let (status, panels) = app.get(46, &uri("/infos")).await;
    assert_eq!(status, StatusCode::OK, "{panels}");
    let kinds: Vec<&str> = panels["panels"].as_array().unwrap().iter().map(|p| p["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["reglement", "aide", "recrutement"]);
    let rules = &panels["panels"][0];
    assert_eq!((rules["title"].as_str(), rules["channelId"].as_str()), (Some(""), None));
    assert_eq!(rules["defaultFooter"], "En restant sur le serveur, tu acceptes ce règlement.");
    assert_eq!(panels["panels"][2]["defaultTitle"], "📝 Le clan recrute !");
    assert_eq!((&panels["acceptRole"], panels["acceptances"]["total"].as_i64()), (&Value::Null, Some(0)));

    // Saisie refusée, panneau inconnu, écriture sans en-tête CSRF : rien n'est enregistré.
    let mut wrong = texts("Règles");
    wrong["imageUrl"] = json!("http://exemple.fr/a.png");
    let (status, body) = app.write(46, Method::PUT, &uri("/infos/reglement"), wrong).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["error"].as_str().unwrap().contains("https"), "{body}");
    assert_eq!(app.write(46, Method::PUT, &uri("/infos/accueil"), texts("x")).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        app.write_without_csrf(46, Method::PUT, &uri("/infos/reglement"), texts("Règles")).await,
        StatusCode::FORBIDDEN
    );
    assert!(app.journal().await.is_empty());

    let (status, saved) = app.write(46, Method::PUT, &uri("/infos/reglement"), texts("  Règles ")).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let rules = &saved["panels"][0];
    assert_eq!((rules["title"].as_str(), rules["footer"].as_str()), (Some("Règles"), Some("")));
    assert_eq!(rules["updatedBy"]["id"], "46");
    assert_eq!(app.journal().await, vec!["infos.textes"]);
    // Borné au serveur : l'autre serveur garde les textes par défaut.
    let elsewhere = infos::get(app.db(), &OTHER_GUILD.to_string(), Kind::Reglement).await.unwrap();
    assert_eq!(elsewhere.title, None);
}

#[tokio::test]
async fn an_admin_outside_the_clan_writes_nothing() {
    let app = App::new().await;
    app.grant_manage_guild(47);
    assert_eq!(app.get(47, &uri("/infos")).await.0, StatusCode::OK);
    let (status, body) = app.write(47, Method::PUT, &uri("/infos/reglement"), texts("Règles")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(app.journal().await.is_empty());
}

#[tokio::test]
async fn the_staff_closes_the_recruitment_and_sees_who_accepted_the_rules() {
    let app = App::new().await;
    app.grant_manage_guild(46);
    // Bruno (membre) a accepté le règlement ; le visiteur, hors du clan, a cliqué
    // aussi, mais rien n'est noté à son nom.
    let guild = GUILD.to_string();
    infos::note_acceptance(app.db(), &guild, "43", true, DbTime::now()).await.unwrap();
    assert_eq!(infos::note_acceptance(app.db(), &guild, "47", false, DbTime::now()).await.unwrap(), None);
    infos::accept(app.db(), &OTHER_GUILD.to_string(), "44", DbTime::now()).await.unwrap();

    let mut closed = texts("");
    closed["open"] = json!(false);
    // Le pied de page n'existe que sous le règlement.
    closed["footer"] = json!("Ignoré");
    let (status, saved) = app.write(46, Method::PUT, &uri("/infos/recrutement"), closed).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let recruitment = &saved["panels"][2];
    assert_eq!((recruitment["open"].as_bool(), recruitment["footer"].as_str()), (Some(false), Some("")));
    assert_eq!(saved["acceptances"]["total"], 1);
    let first = &saved["acceptances"]["recent"][0];
    assert_eq!((first["member"]["id"].as_str(), first["member"]["name"].as_str()), (Some("43"), Some("Bruno")));
    assert!(first["acceptedAt"].as_str().is_some_and(|at| at.ends_with('Z')), "{first}");
}

/// Salon du règlement ; rôle du bot (utilisateur 2).
const RULES: u64 = 520;
const BOT_ROLE: u64 = 820;

/// Pose le bot sur le serveur : son rôle voit, écrit et intègre des liens partout.
fn add_bot(app: &App) {
    use twilight_model::gateway::payload::incoming::{MemberAdd, RoleCreate};
    let role = json!({
        "id": BOT_ROLE.to_string(), "name": "Bot", "color": 0, "hoist": false, "managed": true, "mentionable": false,
        "permissions": "19456", "position": 5, "flags": 0,
        "colors": { "primary_color": 0, "secondary_color": null, "tertiary_color": null }
    });
    app.ctx.cache.update(&RoleCreate { guild_id: Id::new(GUILD), role: serde_json::from_value(role).unwrap() });
    let member = json!({
        "guild_id": GUILD.to_string(),
        "user": { "id": "2", "username": "bot", "global_name": null, "avatar": null, "discriminator": "0", "bot": true },
        "roles": [BOT_ROLE.to_string()], "joined_at": "2026-01-01T00:00:00.000000+00:00",
        "deaf": false, "mute": false, "flags": 0
    });
    app.ctx.cache.update(&serde_json::from_value::<MemberAdd>(member).unwrap());
}

/// Salon #règlement dont la catégorie refuse « Envoyer des messages » à @everyone ;
/// `bot_allowed` : le rôle du bot y a son exception.
fn add_rules_channel(app: &App, bot_allowed: bool) {
    use twilight_model::gateway::payload::incoming::ChannelCreate;
    let mut overwrites = vec![json!({ "id": GUILD.to_string(), "type": 0, "allow": "0", "deny": "2048" })];
    if bot_allowed {
        overwrites.push(json!({ "id": BOT_ROLE.to_string(), "type": 0, "allow": "2048", "deny": "0" }));
    }
    let channel = json!({
        "id": RULES.to_string(), "type": 0, "guild_id": GUILD.to_string(), "name": "règlement", "position": 1,
        "permission_overwrites": overwrites
    });
    app.ctx.cache.update(&ChannelCreate(serde_json::from_value(channel).unwrap()));
}

#[tokio::test]
async fn a_panel_the_bot_cannot_post_in_is_reported_and_its_text_kept() {
    // Bug du 6 décembre 2026 : règlement non publié, enregistrement annoncé comme réussi.
    let app = App::new().await;
    app.grant_manage_guild(46);
    add_bot(&app);
    add_rules_channel(&app, false);
    infos::set_channel(app.db(), &GUILD.to_string(), Kind::Reglement, &RULES.to_string(), DbTime::now()).await.unwrap();
    let expected = "Je ne peux pas publier le panneau Règlement dans #règlement : il me manque « Envoyer des \
                    messages ». Donne ce droit à mon rôle dans le salon ou sa catégorie.";

    let (status, panels) = app.get(46, &uri("/infos")).await;
    assert_eq!(status, StatusCode::OK, "{panels}");
    assert_eq!(panels["panels"][0]["publishProblem"], expected);
    assert_eq!(panels["panels"][1]["publishProblem"], Value::Null, "pas de salon : rien à signaler");

    // Le texte est enregistré et journalisé quand même ; la réponse dit pourquoi il n'est pas publié.
    let (status, saved) = app.write(46, Method::PUT, &uri("/infos/reglement"), texts("Règles")).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(
        (saved["panels"][0]["title"].as_str(), &saved["panels"][0]["publishProblem"]),
        (Some("Règles"), &json!(expected))
    );
    assert_eq!(app.journal().await, vec!["infos.textes"]);

    // Exception du bot ajoutée : plus rien à signaler.
    add_rules_channel(&app, true);
    let (_, panels) = app.get(46, &uri("/infos")).await;
    assert_eq!(panels["panels"][0]["publishProblem"], Value::Null);
}
