//! Routes des pages du lot 2 : ops et présences, alerte raid.
//! Fusionnées dans le routeur de l'API (même garde, même CSRF, mêmes erreurs).

use super::{absences, bonsplans, ops, raid};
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
        // Bons plans (lot 3) : liste, proposition, relecture, vote, retrait.
        .route("/guilds/{guild}/bons-plans", get(bonsplans::show).post(bonsplans::propose))
        .route("/guilds/{guild}/bons-plans/{plan}", delete(bonsplans::withdraw))
        .route("/guilds/{guild}/bons-plans/{plan}/decision", post(bonsplans::review))
        .route("/guilds/{guild}/bons-plans/{plan}/vote", put(bonsplans::vote))
}
