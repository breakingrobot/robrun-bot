pub mod accueil;
pub mod aide;
pub mod annonces;
pub mod audit;
pub mod bonsplans;
pub mod candidature;
pub mod cibles;
pub mod clans;
pub mod cycle;
pub mod depart;
pub mod encyclopedie;
pub mod equipes;
pub mod guerre;
pub mod infos;
pub mod installation;
pub mod mates;
pub mod minuteurs;
pub mod notifications;
pub mod ops;
pub mod page_publique;
pub mod panneaux;
pub mod permissions;
pub mod raid;
pub mod sanctions;
pub mod stats;
pub mod status;
pub mod status_lot1;
pub mod status_lot2;
pub mod steam;
pub mod vocaux;
pub mod wiki;

/// Motif `LIKE` « contient », avec échappement des jokers saisis par l'utilisateur.
#[allow(dead_code)]
pub fn like_contains(query: &str) -> String {
    let escaped = query.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
    format!("%{escaped}%")
}
