//! Routes des pages du lot 2 : ops et présences, alerte raid, cibles de raid, clans adverses, recherche de mates,
//! notifications, sanctions, bons plans.
//! Fusionnées dans le routeur de l'API (même garde, même CSRF, mêmes erreurs).

use super::{absences, bonsplans, cibles, clans, mates, minuteurs, notifications, ops, raid, sanctions, stats};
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
        // Cibles de raid : galerie, captures, fiche, statut, intérêt, conversion en op, export.
        .route("/guilds/{guild}/cibles", get(cibles::show))
        .route("/guilds/{guild}/cibles.csv", get(cibles::export))
        .route("/guilds/{guild}/cibles/{cible}", put(cibles::update))
        .route("/guilds/{guild}/cibles/{cible}/captures/{position}", get(cibles::capture))
        .route("/guilds/{guild}/cibles/{cible}/statut", put(cibles::set_status))
        .route("/guilds/{guild}/cibles/{cible}/interet", put(cibles::set_interest))
        .route("/guilds/{guild}/cibles/{cible}/op", post(cibles::convert))
        // Clans adverses : liste, fiche, statut, notes du staff, affrontements saisis.
        .route("/guilds/{guild}/clans", get(clans::list).post(clans::create))
        .route("/guilds/{guild}/clans/{clan}", get(clans::show).put(clans::edit).delete(clans::delete))
        .route("/guilds/{guild}/clans/{clan}/statut", put(clans::set_status))
        .route("/guilds/{guild}/clans/{clan}/notes", post(clans::add_note))
        .route("/guilds/{guild}/clans/{clan}/notes/{note}", delete(clans::delete_note))
        .route("/guilds/{guild}/clans/{clan}/affrontements", post(clans::add_clash))
        .route("/guilds/{guild}/clans/{clan}/affrontements/{clash}", delete(clans::delete_clash))
        // Minuteurs : tableau, lancer, arrêter, relancer, améliorations, durées de référence.
        .route("/guilds/{guild}/minuteurs", get(minuteurs::show).post(minuteurs::start))
        .route("/guilds/{guild}/minuteurs/ameliorations", put(minuteurs::save_upgrades))
        .route("/guilds/{guild}/minuteurs/reglages/{key}", put(minuteurs::save_setting))
        .route("/guilds/{guild}/minuteurs/{timer}", delete(minuteurs::stop))
        .route("/guilds/{guild}/minuteurs/{timer}/relance", post(minuteurs::relaunch))
        // Recherche de mates : tableau, lancer, place, clôture, abonnements.
        .route("/guilds/{guild}/mates", get(mates::show))
        .route("/guilds/{guild}/mates/recherches", post(mates::launch))
        .route("/guilds/{guild}/mates/recherches/{search}/place", put(mates::join).delete(mates::leave))
        .route("/guilds/{guild}/mates/recherches/{search}/cloture", post(mates::close))
        .route("/guilds/{guild}/mates/abonnements", put(mates::set_subscriptions))
        // Notifications personnelles : réglages, heures de silence, défauts du staff.
        .route("/guilds/{guild}/notifications", get(notifications::show))
        .route("/guilds/{guild}/notifications/types/{kind}", put(notifications::set_choice))
        .route(
            "/guilds/{guild}/notifications/silence",
            put(notifications::set_quiet).delete(notifications::clear_quiet),
        )
        .route("/guilds/{guild}/notifications/defauts/{kind}", put(notifications::set_default))
        // Sanctions : historique, avertissement ou note, levée.
        .route("/guilds/{guild}/sanctions", get(sanctions::show).post(sanctions::create))
        .route("/guilds/{guild}/sanctions/{sanction}/levee", post(sanctions::lift))
        // Bons plans (lot 3) : liste, proposition, relecture, vote, retrait.
        .route("/guilds/{guild}/bons-plans", get(bonsplans::show).post(bonsplans::propose))
        .route("/guilds/{guild}/bons-plans/{plan}", delete(bonsplans::withdraw))
        .route("/guilds/{guild}/bons-plans/{plan}/decision", post(bonsplans::review))
        .route("/guilds/{guild}/bons-plans/{plan}/vote", put(bonsplans::vote))
        // Classements : par cycle ou de tous les temps, années de prison déclarées.
        .route("/guilds/{guild}/stats", get(stats::show))
        .route("/guilds/{guild}/stats/prison", put(stats::declare))
}
