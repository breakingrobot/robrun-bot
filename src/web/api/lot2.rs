//! Routes des pages du lot 2 : ops et présences, alerte raid, clans adverses.
//! Fusionnées dans le routeur de l'API (même garde, même CSRF, mêmes erreurs).

use super::{absences, clans, ops, raid};
use crate::context::Context;
use axum::{
    Router,
    routing::{delete, get, post, put},
};

pub fn routes() -> Router<Context> {
    Router::new()
        // Ops : tableau, création, réponses, clôture, export calendrier.
        .route("/guilds/{guild}/ops", get(ops::show).post(ops::create))
        .route("/guilds/{guild}/ops.ics", get(ops::calendar))
        .route("/guilds/{guild}/ops/assiduite", get(absences::attendance))
        .route("/guilds/{guild}/ops/{op}/reponse", put(ops::answer))
        .route("/guilds/{guild}/ops/{op}/cloture", post(ops::close))
        // Absences déclarées.
        .route("/guilds/{guild}/absences", get(absences::mine).post(absences::create))
        .route("/guilds/{guild}/absences/{absence}", delete(absences::delete))
        // Alerte raid : tableau, bases, alertes, « J'arrive », clôture, rôle Défense.
        .route("/guilds/{guild}/raid", get(raid::show))
        .route("/guilds/{guild}/raid/bases/{team}", put(raid::save_base))
        .route("/guilds/{guild}/raid/alertes", post(raid::raise))
        .route("/guilds/{guild}/raid/alertes/{alert}/arrive", put(raid::respond))
        .route("/guilds/{guild}/raid/alertes/{alert}/cloture", post(raid::close))
        .route("/guilds/{guild}/raid/defense", put(raid::set_defense))
        // Clans adverses : liste, fiche, statut, notes du staff, affrontements saisis.
        .route("/guilds/{guild}/clans", get(clans::list).post(clans::create))
        .route("/guilds/{guild}/clans/{clan}", get(clans::show).put(clans::edit).delete(clans::delete))
        .route("/guilds/{guild}/clans/{clan}/statut", put(clans::set_status))
        .route("/guilds/{guild}/clans/{clan}/notes", post(clans::add_note))
        .route("/guilds/{guild}/clans/{clan}/notes/{note}", delete(clans::delete_note))
        .route("/guilds/{guild}/clans/{clan}/affrontements", post(clans::add_clash))
        .route("/guilds/{guild}/clans/{clan}/affrontements/{clash}", delete(clans::delete_clash))
}
