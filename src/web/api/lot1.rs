//! Routes des pages du lot 1 : accueil en direct, cycles, équipes, membres.
//! Fusionnées dans le routeur de l'API (même garde, même CSRF, mêmes erreurs).

use super::{accueil, activite, cycles, equipes, membres};
use crate::context::Context;
use axum::{
    Router,
    routing::{delete, get, patch, post, put},
};

pub fn routes() -> Router<Context> {
    Router::new()
        .route("/guilds/{guild}/accueil", get(accueil::home))
        // Cycles, objectifs du jour, vote du prochain serveur de jeu.
        .route("/guilds/{guild}/cycles", get(cycles::list).post(cycles::open))
        .route("/guilds/{guild}/cycles/{cycle}", get(cycles::show))
        .route("/guilds/{guild}/cycles/{cycle}/wipe", put(cycles::set_wipe))
        .route("/guilds/{guild}/cycles/{cycle}/cloture", post(cycles::close))
        .route("/guilds/{guild}/objectifs/{day}", put(cycles::set_goal))
        .route("/guilds/{guild}/propositions", post(cycles::propose))
        .route("/guilds/{guild}/propositions/{proposal}/vote", put(cycles::cast_vote))
        // Équipes et réserve.
        .route("/guilds/{guild}/cycles/{cycle}/equipes", get(equipes::show).post(equipes::create))
        .route("/guilds/{guild}/cycles/{cycle}/reserve", post(equipes::reserve_join))
        .route("/guilds/{guild}/cycles/{cycle}/reserve/{user}", delete(equipes::reserve_leave))
        .route("/guilds/{guild}/cycles/{cycle}/completion", post(equipes::autofill))
        .route("/guilds/{guild}/equipes/{team}", patch(equipes::edit).delete(equipes::delete))
        .route("/guilds/{guild}/equipes/{team}/membres", post(equipes::join))
        .route("/guilds/{guild}/equipes/{team}/membres/{user}", delete(equipes::leave))
        .route("/guilds/{guild}/equipes/{team}/capitaine", put(equipes::set_captain))
        .route("/guilds/{guild}/equipes/{team}/reconduction", post(equipes::renew))
        // Membres et comptes Steam.
        .route("/guilds/{guild}/membres", get(membres::list))
        .route("/guilds/{guild}/membres/{user}", get(membres::show))
        .route(
            "/guilds/{guild}/membres/{user}/steam",
            put(membres::link_for).patch(membres::set_hidden).delete(membres::unlink),
        )
        .route("/guilds/{guild}/membres/{user}/creneau", put(membres::set_slot))
        .route("/guilds/{guild}/carte-chaleur", get(activite::heatmap))
}
