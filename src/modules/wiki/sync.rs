//! Synchronisation avec ROB RUN Wiki : une fois par jour, l'index des
//! braquages, celui des bâtiments, puis chaque page, une requête toutes les
//! quelques secondes (User-Agent du bot, délai d'expiration).
//!
//! Une page illisible (réseau, structure changée) garde sa dernière version
//! valide et un avertissement est tracé ; `/config etat` montre la dernière
//! lecture réussie. Une cible n'est retirée qu'après une lecture complète
//! sans aucun échec.

use super::{
    BASE_URL, Kind, Target,
    parse::{self, BuildingRow, HeistRow, Page},
    service::{self, SyncState},
};
use crate::{
    context::Context,
    util::{format::truncate, http, time::DbTime},
};
use anyhow::{Result, bail};
use sqlx::SqlitePool;
use std::{future::Future, time::Duration};

/// Pause entre deux requêtes : le wiki est un projet bénévole.
const PAUSE: Duration = Duration::from_secs(4);
const TIMEOUT: Duration = Duration::from_secs(20);
/// Une page du wiki pèse ~150 ko ; au-delà, ce n'est plus une page normale.
const BODY_MAX: usize = 2 * 1024 * 1024;
/// Lecture quotidienne ; après un échec, nouvel essai six heures plus tard.
const EVERY: i64 = 24 * 3600;
const RETRY: i64 = 6 * 3600;
/// Le démarrage du bot passe d'abord.
const STARTUP_DELAY: Duration = Duration::from_secs(90);
/// Fréquence des vérifications (échéance de lecture, panneaux à republier).
const CHECK_EVERY: Duration = Duration::from_secs(30 * 60);
/// Un passage sur douze (toutes les six heures) réédite les panneaux même sans
/// changement, pour republier un panneau supprimé à la main.
const FORCE_EVERY: u32 = 12;
/// Longueur gardée de l'erreur du dernier passage.
const ERROR_MAX: usize = 600;

/// Lecture d'une page : HTTP en service, extraits fictifs dans les tests.
pub trait Fetch {
    fn get(&self, url: &str) -> impl Future<Output = Result<String>> + Send;
}

/// Client HTTP partagé du bot.
pub struct Http;

impl Fetch for Http {
    async fn get(&self, url: &str) -> Result<String> {
        let response = http::client().get(url).timeout(TIMEOUT).send().await?.error_for_status()?;
        let body = response.text().await?;
        if body.len() > BODY_MAX {
            bail!("page de {} octets, trop grande", body.len());
        }
        Ok(body)
    }
}

/// Faut-il relire le wiki ? Jamais lu, dernière lecture réussie il y a plus
/// d'un jour, ou dernier échec il y a plus de six heures.
pub fn due(state: &SyncState, now: DbTime) -> bool {
    let Some(last) = state.last_attempt_at else { return true };
    let wait = if state.last_error.is_none() { EVERY } else { RETRY };
    now.unix() - last.unix() >= wait
}

/// Bilan d'un passage.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Pages lues (index compris).
    pub read: usize,
    /// Pages illisibles, avec la raison.
    pub failed: Vec<String>,
    /// Cibles enregistrées.
    pub saved: usize,
    /// Cibles retirées du wiki (lecture complète seulement).
    pub removed: u64,
}

/// Cible d'un braquage : la ligne de l'index (statut, ce qu'il faut) et sa page.
fn heist_target(row: &HeistRow, page: Page, url: String) -> Target {
    Target {
        slug: format!("{}/{}", Kind::Heist.folder(), row.slug),
        kind: Kind::Heist,
        name: page.name,
        url,
        category: page.category,
        location: page.location,
        district: page.district,
        status: row.status.or(page.status),
        needs: row.needs.clone(),
        building: page.building.map(|slug| format!("{}/{slug}", Kind::Building.folder())),
        doors: page.doors,
        checked_on: page.checked_on,
        game_version: page.game_version,
    }
}

/// Cible d'un bâtiment ; sa page ne donne pas la version du jeu : celle des
/// braquages vaut pour tout le wiki.
fn building_target(row: &BuildingRow, page: Page, url: String, version: Option<String>) -> Target {
    Target {
        slug: format!("{}/{}", Kind::Building.folder(), row.slug),
        kind: Kind::Building,
        name: page.name,
        url,
        category: page.category,
        location: None,
        district: page.district,
        status: None,
        needs: Vec::new(),
        building: None,
        doors: page.doors,
        checked_on: page.checked_on,
        game_version: page.game_version.or(version),
    }
}

/// Adresse anglaise d'une page.
fn url(folder: &str, slug: &str) -> String {
    format!("{BASE_URL}/en/{folder}/{slug}/")
}

/// Lit une page et la passe à `parse` ; l'erreur est rédigée pour l'état.
async fn read<T>(fetch: &impl Fetch, url: &str, parse: impl Fn(&str) -> Result<T, String>) -> Result<T, String> {
    let body = fetch.get(url).await.map_err(|error| format!("lecture impossible : {error}"))?;
    parse(&body)
}

/// Un passage complet. `pause` sépare deux requêtes (zéro dans les tests).
pub async fn run(db: &SqlitePool, fetch: &impl Fetch, pause: Duration, now: DbTime) -> Result<Report> {
    let mut report = Report::default();
    let indexes = async {
        let heists = read(fetch, &format!("{BASE_URL}/en/robberies/"), parse::heist_index)
            .await
            .map_err(|error| format!("index des braquages : {error}"))?;
        tokio::time::sleep(pause).await;
        let buildings = read(fetch, &format!("{BASE_URL}/en/buildings/"), parse::building_index)
            .await
            .map_err(|error| format!("index des bâtiments : {error}"))?;
        Ok::<_, String>((heists, buildings))
    };
    let (heists, buildings) = match indexes.await {
        Ok(indexes) => indexes,
        Err(error) => {
            tracing::warn!(%error, "wiki : lecture impossible, données précédentes gardées");
            service::record_sync(db, now, 0, 1, Some(&truncate(&error, ERROR_MAX))).await?;
            report.failed.push(error);
            return Ok(report);
        }
    };
    report.read = 2;
    // Pages vues (lues ou gardées) : tout le reste a quitté le wiki.
    let mut seen = Vec::new();
    let mut fresh = Vec::new();
    for row in &heists {
        tokio::time::sleep(pause).await;
        let page_url = url(Kind::Heist.folder(), &row.slug);
        let slug = format!("{}/{}", Kind::Heist.folder(), row.slug);
        match read(fetch, &page_url, |html| parse::page(html, Kind::Heist)).await {
            Ok(page) => {
                report.read += 1;
                fresh.push(heist_target(row, page, page_url));
            }
            Err(error) => {
                tracing::warn!(%slug, %error, "wiki : page illisible, dernière version gardée");
                report.failed.push(format!("{} ({error})", row.name));
            }
        }
        seen.push(slug);
    }
    let previous = service::site_version(&service::targets(db).await?);
    let version = service::site_version(&fresh).or(previous);
    for row in &buildings {
        tokio::time::sleep(pause).await;
        let page_url = url(Kind::Building.folder(), &row.slug);
        let slug = format!("{}/{}", Kind::Building.folder(), row.slug);
        match read(fetch, &page_url, |html| parse::page(html, Kind::Building)).await {
            Ok(page) => {
                report.read += 1;
                // Sans porte verrouillée, un bâtiment n'est pas une cible.
                if !page.doors.is_empty() {
                    fresh.push(building_target(row, page, page_url, version.clone()));
                    seen.push(slug);
                }
            }
            Err(error) => {
                tracing::warn!(%slug, %error, "wiki : page illisible, dernière version gardée");
                report.failed.push(format!("{} ({error})", row.name));
                seen.push(slug);
            }
        }
    }
    for target in &fresh {
        service::save_target(db, target, now).await?;
    }
    report.saved = fresh.len();
    if report.failed.is_empty() {
        report.removed = service::retain(db, &seen).await?;
    }
    let error = (!report.failed.is_empty()).then(|| {
        let count = report.failed.len();
        truncate(&format!("{count} page(s) illisible(s) : {}", report.failed.join(" ; ")), ERROR_MAX)
    });
    service::record_sync(db, now, report.read as i64, report.failed.len() as i64, error.as_deref()).await?;
    Ok(report)
}

/// Lance la tâche : lecture quotidienne du wiki, puis mise à jour des panneaux.
pub fn spawn(ctx: Context) {
    tokio::spawn(async move {
        tokio::time::sleep(STARTUP_DELAY).await;
        let mut ticker = tokio::time::interval(CHECK_EVERY);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut passes: u32 = 0;
        loop {
            ticker.tick().await;
            match service::sync_state(&ctx.db).await {
                Ok(state) if due(&state, DbTime::now()) => match run(&ctx.db, &Http, PAUSE, DbTime::now()).await {
                    Ok(report) => tracing::info!(
                        read = report.read,
                        failed = report.failed.len(),
                        saved = report.saved,
                        removed = report.removed,
                        "wiki : lecture terminée"
                    ),
                    Err(error) => tracing::warn!(?error, "wiki : lecture interrompue"),
                },
                Ok(_) => {}
                Err(error) => tracing::warn!(?error, "wiki : état de la synchronisation illisible"),
            }
            let force = passes.is_multiple_of(FORCE_EVERY);
            passes = passes.wrapping_add(1);
            super::panel::publish_all(&ctx, force).await;
        }
    });
    tracing::info!("tâche du wiki démarrée (lecture quotidienne, panneaux toutes les 30 minutes)");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::wiki::service::tests::temp_db;
    use crate::util::time::utc;
    use std::collections::HashMap;
    use std::sync::Mutex;

    // Extraits FICTIFS, écrits à la main (structure seule, noms inventés).
    const HEISTS: &str = r#"<main><section class="robbery-compare"><table><tbody>
        <tr><th scope="row"><a href="/en/robberies/test-vault/">Test Vault</a></th><td>Bank</td>
          <td><a href="/x">Drill</a></td><td>-</td><td>Gold</td><td><span class="robbery-compare-status available">Available</span></td></tr>
        </tbody></table></section></main>"#;
    const BUILDINGS: &str = r#"<main>
        <a class="location-card" href="/en/buildings/test_bank/"><h2>Test Bank</h2></a>
        <a class="location-card" href="/en/buildings/test_kiosk/"><h2>Test Kiosk</h2></a></main>"#;
    const VAULT: &str = r#"<main><h1>Test Vault</h1><figure><figcaption class="available">Now</figcaption></figure>
        <p class="data-checked">Data checked: <time datetime="2026-11-12">x</time> · game version 0.9.1</p></main>"#;
    const BANK: &str = r#"<main><h1>Test Bank</h1><p class="poi-summary">Locked areas open with: Drill.</p>
        <section><h2>Keys and locked rooms</h2><div class="poi-keys"><article><h3>Drill<small>opens the vault</small></h3>
        <ul><li><b>2</b> large safes</li></ul><p>Bring: <a href="/m">Mini Drill</a> ×2 — one per large safe.</p></article></div></section></main>"#;
    const KIOSK: &str = r#"<main><h1>Test Kiosk</h1></main>"#;

    /// Wiki fictif : une adresse → une page, ou une erreur réseau.
    struct Fake(Mutex<HashMap<String, Result<String, String>>>);

    impl Fake {
        fn new(pages: &[(&str, Result<&str, &str>)]) -> Self {
            let pages = pages
                .iter()
                .map(|(path, page)| (format!("{BASE_URL}/en/{path}"), page.map(str::to_owned).map_err(str::to_owned)))
                .collect();
            Self(Mutex::new(pages))
        }

        fn set(&self, path: &str, page: Result<&str, &str>) {
            let page = page.map(str::to_owned).map_err(str::to_owned);
            self.0.lock().unwrap().insert(format!("{BASE_URL}/en/{path}"), page);
        }

        fn full() -> Self {
            Self::new(&[
                ("robberies/", Ok(HEISTS)),
                ("buildings/", Ok(BUILDINGS)),
                ("robberies/test-vault/", Ok(VAULT)),
                ("buildings/test_bank/", Ok(BANK)),
                ("buildings/test_kiosk/", Ok(KIOSK)),
            ])
        }
    }

    impl Fetch for Fake {
        async fn get(&self, url: &str) -> Result<String> {
            let page = self.0.lock().unwrap().get(url).cloned();
            match page {
                Some(Ok(body)) => Ok(body),
                Some(Err(error)) => bail!("{error}"),
                None => bail!("404 sur {url}"),
            }
        }
    }

    #[tokio::test]
    async fn a_full_pass_saves_heists_and_buildings_with_locked_doors() {
        let (db, dir) = temp_db().await;
        let now = utc(2026, 12, 6, 4, 0, 0);
        let report = run(&db, &Fake::full(), Duration::ZERO, now).await.unwrap();
        assert_eq!((report.read, report.saved, report.failed.len()), (5, 2, 0));
        let targets = service::targets(&db).await.unwrap();
        let slugs: Vec<&str> = targets.iter().map(|t| t.slug.as_str()).collect();
        assert_eq!(slugs, ["robberies/test-vault", "buildings/test_bank"], "kiosque sans porte : pas une cible");
        let bank = &targets[1];
        assert_eq!(bank.url, "https://robrunwiki.com/en/buildings/test_bank/", "lien vers la page source");
        assert_eq!(bank.kit().count(&[super::super::Tool::MiniDrill]), 2);
        assert_eq!(bank.game_version.as_deref(), Some("0.9.1"), "version des pages de braquage");
        let vault = &targets[0];
        assert_eq!(
            (vault.needs.clone(), vault.status),
            (vec!["Drill".to_owned()], Some(super::super::Availability::Available))
        );
        let state = service::sync_state(&db).await.unwrap();
        assert_eq!((state.last_success_at, state.last_error), (Some(now), None));
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn an_unreadable_page_keeps_its_last_valid_version_and_nothing_is_erased() {
        let (db, dir) = temp_db().await;
        let first = utc(2026, 12, 6, 4, 0, 0);
        let wiki = Fake::full();
        run(&db, &wiki, Duration::ZERO, first).await.unwrap();
        let before = service::targets(&db).await.unwrap();

        // Structure changée sur la banque, réseau coupé sur le braquage.
        wiki.set("buildings/test_bank/", Ok(&BANK.replace("<article", "<div")));
        wiki.set("robberies/test-vault/", Err("délai dépassé"));
        let later = utc(2026, 12, 7, 4, 0, 0);
        let report = run(&db, &wiki, Duration::ZERO, later).await.unwrap();
        assert_eq!(report.failed.len(), 2);
        assert_eq!(service::targets(&db).await.unwrap(), before, "dernières données valides gardées");
        let state = service::sync_state(&db).await.unwrap();
        assert_eq!(state.last_success_at, Some(first));
        let error = state.last_error.unwrap();
        assert!(error.contains("2 page(s)") && error.contains("Test Bank") && error.contains("délai"), "{error}");

        // Index illisible : rien n'est touché.
        wiki.set("robberies/", Ok("<main>Maintenance</main>"));
        let report = run(&db, &wiki, Duration::ZERO, utc(2026, 12, 8, 4, 0, 0)).await.unwrap();
        assert_eq!((report.read, report.saved), (0, 0));
        assert!(service::sync_state(&db).await.unwrap().last_error.unwrap().contains("index des braquages"));
        assert_eq!(service::targets(&db).await.unwrap(), before);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_target_gone_from_the_wiki_is_removed_only_after_a_complete_pass() {
        let (db, dir) = temp_db().await;
        let wiki = Fake::full();
        run(&db, &wiki, Duration::ZERO, utc(2026, 12, 6, 4, 0, 0)).await.unwrap();
        // La banque n'a plus de porte, et le braquage ne se lit plus : rien n'est retiré.
        wiki.set("buildings/test_bank/", Ok(KIOSK));
        wiki.set("robberies/test-vault/", Err("panne"));
        run(&db, &wiki, Duration::ZERO, utc(2026, 12, 7, 4, 0, 0)).await.unwrap();
        assert_eq!(service::targets(&db).await.unwrap().len(), 2, "échec partiel : rien d'effacé");
        wiki.set("robberies/test-vault/", Ok(VAULT));
        let report = run(&db, &wiki, Duration::ZERO, utc(2026, 12, 8, 4, 0, 0)).await.unwrap();
        assert_eq!(report.removed, 1);
        assert_eq!(service::targets(&db).await.unwrap().len(), 1);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_wiki_is_read_daily_and_retried_six_hours_after_a_failure() {
        let at = |hour| utc(2026, 12, 6, hour, 0, 0);
        assert!(due(&SyncState::default(), at(0)), "jamais lu");
        let ok = SyncState { last_attempt_at: Some(at(0)), last_success_at: Some(at(0)), ..SyncState::default() };
        assert!(!due(&ok, at(23)));
        assert!(due(&ok, utc(2026, 12, 7, 0, 0, 0)));
        let failed = SyncState { last_error: Some("x".into()), ..ok };
        assert!(!due(&failed, at(5)));
        assert!(due(&failed, at(6)));
    }
}
