//! Annonces : les annonces Steam du jeu (patch notes) publiées dans un salon,
//! au rendu propre, sans doublon, avec un résumé facultatif rédigé par un Lead.
//! Pas de résumé automatique.
//!
//! Ce fichier tient les règles pures (que publier, résumé) ; Steam, la base,
//! Discord et le site sont dans les sous-modules.

pub mod actions;
pub mod bbcode;
pub mod commands;
pub mod config;
pub mod cron;
pub mod interactions;
pub mod publish;
pub mod service;
pub mod source;
pub mod staff;
pub mod views;

use crate::modules::{
    status::{ModuleStatus, module, required_ref},
    status_lot1::Probe,
};
use crate::util::time::DbTime;
use config::AnnonceConfig;
use jiff::SignedDuration;

/// Annonces demandées à Steam à chaque passage (les plus récentes).
pub const FETCH_COUNT: u32 = 10;
/// Au réglage du salon, les annonces de moins de 24 h sont publiées ; les plus
/// anciennes vont droit à l'historique (pas de déluge).
pub const SETUP_GRACE_HOURS: i64 = 24;
/// Une annonce plus vieille que ça n'est jamais publiée (bot arrêté longtemps).
pub const MAX_AGE_DAYS: i64 = 7;
/// Résumé rédigé par un Lead.
pub const SUMMARY_MAX: usize = 1000;

/// Sort d'une annonce que la base découvre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// À publier dans le salon.
    Publish,
    /// Gardée dans l'historique du site, sans message.
    History,
}

/// Publie une annonce neuve si elle date d'après le réglage du salon (moins la
/// marge du réglage) et n'est pas trop vieille.
pub fn fate(published_at: DbTime, enabled_at: DbTime, now: DbTime) -> Fate {
    let since = enabled_at.0 - SignedDuration::from_hours(SETUP_GRACE_HOURS);
    let too_old = now.0 - published_at.0 > SignedDuration::from_hours(MAX_AGE_DAYS * 24);
    if published_at.0 >= since && !too_old { Fate::Publish } else { Fate::History }
}

/// Résumé saisi : espaces de bord retirés ; vide = pas de résumé.
pub fn parse_summary(raw: &str) -> Result<Option<String>, String> {
    let text = raw.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if text.chars().count() > SUMMARY_MAX {
        return Err(format!("Le résumé tient en {SUMMARY_MAX} caractères au plus."));
    }
    Ok(Some(text.to_owned()))
}

/// Lien d'une annonce : celui de Steam s'il est en `https`, sinon la page des
/// actualités du jeu (jamais un lien d'un autre type sur le site ou Discord).
pub fn steam_url(raw: &str) -> String {
    let raw = raw.trim();
    if raw.starts_with("https://") && !raw.contains(char::is_whitespace) {
        raw.to_owned()
    } else {
        format!("https://store.steampowered.com/news/app/{}", crate::modules::steam::APP_ID)
    }
}

/// État du module pour `/config etat` et le site.
pub fn status(config: &AnnonceConfig, channel: Probe) -> ModuleStatus {
    module(
        "annonces",
        "Annonces",
        true,
        vec![required_ref(
            "Salon des annonces",
            channel(config.channel_id.as_deref()),
            "Sans lui, les annonces Steam ne sont ni relevées ni publiées.",
            "/config annonces salon:#…",
        )],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{modules::status::Status, util::time::utc};

    #[test]
    fn the_module_needs_its_channel() {
        let probe = |id: Option<&str>| id.map(|id| if id == "9" { Err(format!("{id} introuvable")) } else { Ok(()) });
        let fresh = status(&AnnonceConfig::default(), &probe);
        assert_eq!(fresh.status, Status::Incomplete);
        assert_eq!(fresh.checks[0].fix.as_deref(), Some("/config annonces salon:#…"));
        let ready = AnnonceConfig { channel_id: Some("1".into()), enabled_at: None };
        assert_eq!(status(&ready, &probe).status, Status::Ok);
        let deleted = AnnonceConfig { channel_id: Some("9".into()), enabled_at: None };
        assert_eq!(status(&deleted, &probe).status, Status::Incomplete, "salon réglé puis supprimé");
    }

    #[test]
    fn at_setup_only_announcements_of_the_last_day_are_published() {
        let enabled = utc(2026, 12, 5, 20, 0, 0);
        assert_eq!(fate(utc(2026, 12, 5, 9, 0, 0), enabled, enabled), Fate::Publish, "ce matin");
        assert_eq!(fate(utc(2026, 12, 4, 19, 59, 0), enabled, enabled), Fate::History, "avant-hier soir");
        // Plus tard, une annonce neuve part ; une vieille annonce remontée par Steam, non.
        let later = utc(2026, 12, 20, 12, 0, 0);
        assert_eq!(fate(utc(2026, 12, 20, 11, 0, 0), enabled, later), Fate::Publish);
        assert_eq!(fate(utc(2026, 12, 12, 11, 0, 0), enabled, later), Fate::History, "plus de 7 jours");
    }

    #[test]
    fn only_https_links_are_kept() {
        let steam = "https://store.steampowered.com/news/app/4262460/view/5123";
        assert_eq!(steam_url(steam), steam);
        assert_eq!(steam_url("javascript:alert(1)"), "https://store.steampowered.com/news/app/4262460");
        assert_eq!(steam_url("https://a b"), "https://store.steampowered.com/news/app/4262460");
    }

    #[test]
    fn a_summary_is_optional_and_short() {
        assert_eq!(parse_summary("  "), Ok(None));
        assert_eq!(
            parse_summary("  Gros patch : raids rééquilibrés. "),
            Ok(Some("Gros patch : raids rééquilibrés.".into()))
        );
        assert_eq!(parse_summary(&"é".repeat(1000)).map(|s| s.map(|s| s.chars().count())), Ok(Some(1000)));
        assert!(parse_summary(&"x".repeat(1001)).is_err());
    }
}
