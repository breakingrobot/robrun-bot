//! Synchronisation avec ROB RUN Wiki : une fois par jour, l'index des
//! braquages, celui des bâtiments, puis chaque page, une requête toutes les
//! quelques secondes (User-Agent du bot, délai d'expiration, taille bornée,
//! redirections hors du wiki refusées).
//!
//! Une page illisible (réseau, structure changée, cible connue revenue sans
//! porte, ligne d'index illisible) compte comme un échec : sa dernière version
//! valide reste, un avertissement est tracé avec l'erreur complète, et
//! `/config etat` en donne un résumé court. Une cible n'est retirée qu'absente
//! de deux passages complets consécutifs, et jamais quand le wiki en perdrait
//! beaucoup d'un coup.

use super::{
    BASE_URL, Kind, Target,
    parse::{self, BuildingRow, HeistRow, Page},
    service::{self, Pass, SyncState},
};
use crate::{
    context::Context,
    util::{format::truncate, http, time::DbTime},
};
use anyhow::{Result, bail};
use sqlx::SqlitePool;
use std::{future::Future, sync::Arc, time::Duration};

/// Pause entre deux requêtes : le wiki est un projet bénévole.
const PAUSE: Duration = Duration::from_secs(4);
const TIMEOUT: Duration = Duration::from_secs(20);
/// Une page du wiki pèse ~150 ko ; au-delà, ce n'est plus une page normale.
const BODY_MAX: usize = 2 * 1024 * 1024;
/// Seul hôte accepté, redirections comprises.
const HOST: &str = "robrunwiki.com";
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
/// Pages nommées dans le résumé du dernier passage.
const NAMES_SHOWN: usize = 3;
/// Passages complets consécutifs sans une cible avant de la retirer.
const MISSED_BEFORE_REMOVAL: i64 = 2;
/// Retraits au plus d'un coup : au-delà (ou plus d'un quart des cibles), le
/// wiki a sans doute changé de forme et rien n'est retiré.
const REMOVAL_MAX: usize = 2;

/// Lecture d'une page : HTTP en service, extraits fictifs dans les tests.
pub trait Fetch {
    fn get(&self, url: &str) -> impl Future<Output = Result<String>> + Send;
}

/// Adresse servie par le wiki lui-même, en HTTPS (vérifiée après les redirections).
pub fn allowed_url(url: &reqwest::Url) -> bool {
    url.scheme() == "https" && url.host_str() == Some(HOST) && url.port().is_none()
}

/// Taille annoncée trop grande : refusée avant de lire.
fn announced_too_big(length: Option<u64>) -> bool {
    length.is_some_and(|length| length > BODY_MAX as u64)
}

/// Ajoute un morceau de page, en refusant au-delà de [`BODY_MAX`].
fn append_capped(body: &mut Vec<u8>, chunk: &[u8]) -> Result<()> {
    if body.len() + chunk.len() > BODY_MAX {
        bail!("page de plus de {BODY_MAX} octets, refusée");
    }
    body.extend_from_slice(chunk);
    Ok(())
}

/// Client HTTP partagé du bot.
pub struct Http;

impl Fetch for Http {
    async fn get(&self, url: &str) -> Result<String> {
        let mut response = http::client().get(url).timeout(TIMEOUT).send().await?.error_for_status()?;
        if !allowed_url(response.url()) {
            bail!("redirection hors de {HOST} refusée ({})", response.url().host_str().unwrap_or("?"));
        }
        if announced_too_big(response.content_length()) {
            bail!("page annoncée trop grande ({} octets)", response.content_length().unwrap_or_default());
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            append_capped(&mut body, &chunk)?;
        }
        Ok(String::from_utf8_lossy(&body).into_owned())
    }
}

/// Faut-il relire le wiki ? Jamais lu, dernier passage sans échec il y a plus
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
    /// Pages ou lignes d'index illisibles, par leur nom (l'erreur complète est tracée).
    pub failed: Vec<String>,
    /// Cibles enregistrées.
    pub saved: usize,
    /// Cibles retirées du wiki.
    pub removed: u64,
    /// Les cibles en base ont changé (nouvelles, modifiées ou retirées).
    pub changed: bool,
    /// Première lecture réussie des index.
    pub first: bool,
}

impl Report {
    /// Les panneaux sont à republier tout de suite : les données ont changé,
    /// ou c'est la première lecture réussie (le panneau attend « Première
    /// lecture en cours »).
    pub fn refresh_panels(&self) -> bool {
        self.changed || self.first
    }
}

/// Résumé court du dernier passage, pour `/config etat`.
fn summary(failed: &[String]) -> Option<String> {
    if failed.is_empty() {
        return None;
    }
    let mut names = failed.iter().take(NAMES_SHOWN).cloned().collect::<Vec<_>>().join(", ");
    if failed.len() > NAMES_SHOWN {
        names.push_str(", …");
    }
    Some(truncate(&format!("{} page(s) illisible(s) : {names}", failed.len()), 300))
}

/// Retraits permis d'un coup : pas plus de [`REMOVAL_MAX`] ni d'un quart des cibles.
pub fn removal_allowed(removed: usize, total: usize) -> bool {
    removed <= REMOVAL_MAX && removed * 4 <= total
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
        version_from_heists: false,
        qualifier: None,
    }
}

/// Cible d'un bâtiment ; sa page ne donne pas la version du jeu : celle des
/// braquages vaut pour tout le wiki, et les crédits le disent.
fn building_target(row: &BuildingRow, page: Page, url: String, version: Option<String>) -> Target {
    let version_from_heists = page.game_version.is_none() && version.is_some();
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
        version_from_heists,
        qualifier: None,
    }
}

/// Adresse anglaise d'une page.
fn url(folder: &str, slug: &str) -> String {
    format!("{BASE_URL}/en/{folder}/{slug}/")
}

/// Lit une page et la passe à `parse` ; l'erreur (complète) va aux traces.
async fn read<T>(fetch: &impl Fetch, url: &str, parse: impl Fn(&str) -> Result<T, String>) -> Result<T, String> {
    let body = fetch.get(url).await.map_err(|error| format!("lecture impossible : {error}"))?;
    parse(&body)
}

/// Un passage complet. `pause` sépare deux requêtes (zéro dans les tests) ;
/// `clock` donne l'heure. L'essai est noté à son début (le calendrier de
/// [`due`] en part, sans glisser d'un jour à l'autre) ; la lecture réussie et
/// les cibles à sa fin : les pages prennent plusieurs minutes, et rien n'est
/// enregistré avant la dernière.
pub async fn run(db: &SqlitePool, fetch: &impl Fetch, pause: Duration, clock: impl Fn() -> DbTime) -> Result<Report> {
    let started = clock();
    let mut report = Report::default();
    let before = service::targets(db).await?;
    let never_read = service::sync_state(db).await?.last_index_at.is_none();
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
            tracing::warn!(%error, "wiki : index illisibles, données précédentes gardées");
            let pass = Pass { index_read: false, read: 0, failed: 1, error: Some("index illisibles") };
            service::record_sync(db, started, clock(), &pass).await?;
            report.failed.push("index".to_owned());
            return Ok(report);
        }
    };
    report.read = 2;
    for name in heists.unreadable.iter().chain(&buildings.unreadable) {
        tracing::warn!(%name, "wiki : ligne d'index illisible");
        report.failed.push(name.clone());
    }
    let known: Vec<String> = before.iter().map(|target| target.slug.clone()).collect();
    // Pages vues (lues ou gardées) : les autres cibles manquent à ce passage.
    let mut seen = Vec::new();
    let mut fresh = Vec::new();
    for row in &heists.rows {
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
                report.failed.push(row.name.clone());
            }
        }
        seen.push(slug);
    }
    let previous = service::site_version(&before);
    let version = service::site_version(&fresh).or(previous);
    for row in &buildings.rows {
        tokio::time::sleep(pause).await;
        let page_url = url(Kind::Building.folder(), &row.slug);
        let slug = format!("{}/{}", Kind::Building.folder(), row.slug);
        match read(fetch, &page_url, |html| parse::page(html, Kind::Building)).await {
            Ok(page) if !page.doors.is_empty() => {
                report.read += 1;
                fresh.push(building_target(row, page, page_url, version.clone()));
                seen.push(slug);
            }
            // Sans porte verrouillée, un bâtiment n'est pas une cible ; mais une
            // cible connue qui revient sans porte a sans doute changé de forme.
            Ok(_) if known.contains(&slug) => {
                tracing::warn!(%slug, "wiki : cible connue revenue sans porte, dernière version gardée");
                report.failed.push(row.name.clone());
                seen.push(slug);
            }
            Ok(_) => report.read += 1,
            Err(error) => {
                tracing::warn!(%slug, %error, "wiki : page illisible, dernière version gardée");
                report.failed.push(row.name.clone());
                seen.push(slug);
            }
        }
    }
    let now = clock();
    for target in &fresh {
        service::save_target(db, target, now).await?;
    }
    report.saved = fresh.len();
    // Passage complet seulement : les absences comptent ; deux de suite, la cible part.
    if report.failed.is_empty() {
        let gone = service::note_absences(db, &seen, MISSED_BEFORE_REMOVAL).await?;
        let total = service::targets(db).await?.len();
        if removal_allowed(gone.len(), total) {
            report.removed = service::remove(db, &gone).await?;
        } else {
            tracing::warn!(?gone, total, "wiki : trop de cibles disparues d'un coup, rien n'est retiré");
        }
    }
    let error = summary(&report.failed);
    let pass = Pass {
        index_read: true,
        read: report.read as i64,
        failed: report.failed.len() as i64,
        error: error.as_deref(),
    };
    service::record_sync(db, started, now, &pass).await?;
    report.changed = service::targets(db).await? != before;
    report.first = never_read;
    Ok(report)
}

/// Un passage, puis `refresh` (republication des panneaux) dès qu'il change
/// les données ou réussit la première lecture : sans attendre la vérification
/// suivante.
pub async fn pass(
    db: &SqlitePool,
    fetch: &impl Fetch,
    pause: Duration,
    clock: impl Fn() -> DbTime,
    refresh: impl FnOnce(),
) -> Result<Report> {
    let report = run(db, fetch, pause, clock).await?;
    if report.refresh_panels() {
        refresh();
    }
    Ok(report)
}

/// Vérification ordinaire des panneaux à ce tour : aucune si `pass` vient de
/// les republier ; sinon `Some(force)`, forcée un tour sur [`FORCE_EVERY`]
/// (pour republier un panneau supprimé à la main).
fn routine_publish(refreshed: bool, passes: u32) -> Option<bool> {
    (!refreshed).then(|| passes.is_multiple_of(FORCE_EVERY))
}

/// Lance la tâche : lecture quotidienne du wiki ; les panneaux sont
/// republiés dès qu'une lecture change les données, et vérifiés toutes les
/// 30 minutes.
pub fn spawn(ctx: Context) {
    tokio::spawn(async move {
        tokio::time::sleep(STARTUP_DELAY).await;
        let mut ticker = tokio::time::interval(CHECK_EVERY);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut passes: u32 = 0;
        loop {
            ticker.tick().await;
            let mut refreshed = false;
            // Tâche à part : la publication (un appel Discord par serveur) ne
            // retient pas la boucle ; une panique y est tracée, pas perdue.
            let refresh = || {
                refreshed = true;
                let ctx = Arc::clone(&ctx);
                let task = tokio::spawn(async move { super::panel::publish_all(&ctx, true).await });
                tokio::spawn(async move {
                    if let Err(error) = task.await {
                        tracing::error!(?error, "wiki : republication des panneaux interrompue");
                    }
                });
            };
            match service::sync_state(&ctx.db).await {
                Ok(state) if due(&state, DbTime::now()) => {
                    match pass(&ctx.db, &Http, PAUSE, DbTime::now, refresh).await {
                        Ok(report) => tracing::info!(
                            read = report.read,
                            failed = report.failed.len(),
                            saved = report.saved,
                            removed = report.removed,
                            changed = report.changed,
                            "wiki : lecture terminée"
                        ),
                        Err(error) => tracing::warn!(?error, "wiki : lecture interrompue"),
                    }
                }
                Ok(_) => {}
                Err(error) => tracing::warn!(?error, "wiki : état de la synchronisation illisible"),
            }
            let routine = routine_publish(refreshed, passes);
            passes = passes.wrapping_add(1);
            if let Some(force) = routine {
                super::panel::publish_all(&ctx, force).await;
            }
        }
    });
    tracing::info!("tâche du wiki démarrée (lecture quotidienne, panneaux toutes les 30 minutes)");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::wiki::{Availability, Tool, service::tests::temp_db};
    use crate::util::time::utc;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicI8, AtomicUsize, Ordering};

    // Extraits FICTIFS, écrits à la main (structure seule, noms inventés).
    const HEISTS: &str = r#"<main><section class="robbery-compare"><table><tbody>
        <tr><th scope="row"><a href="/en/robberies/test-vault/">Test Vault</a></th><td>Bank</td>
          <td><a href="/x">Drill</a></td><td>-</td><td>Gold</td><td><span class="robbery-compare-status available">Available</span></td></tr>
        </tbody></table></section></main>"#;
    const VAULT: &str = r#"<main><h1>Test Vault</h1><figure><figcaption class="available">Now</figcaption></figure>
        <p class="data-checked">Data checked: <time datetime="2026-11-12">x</time> · game version 0.9.1</p></main>"#;
    const KIOSK: &str = r#"<main><h1>Test Kiosk</h1></main>"#;

    /// Page d'un bâtiment fictif à une porte.
    fn bank(name: &str) -> String {
        format!(
            r#"<main><h1>{name}</h1><p class="poi-summary">Locked areas open with: Drill.</p>
            <section><h2>Keys and locked rooms</h2><div class="poi-keys"><article><h3>Drill<small>opens the vault</small></h3>
            <ul><li><b>2</b> large safes</li></ul><p>Bring: <a href="/m">Mini Drill</a> ×2 — one per large safe.</p></article></div></section></main>"#
        )
    }

    /// Index des bâtiments : une carte par chemin.
    fn cards(slugs: &[&str]) -> String {
        let cards: String = slugs
            .iter()
            .map(|slug| {
                let name = slug.replace('_', " ");
                format!(r#"<a class="location-card" href="/en/buildings/{slug}/"><h2>Name {name}</h2></a>"#)
            })
            .collect();
        format!("<main>{cards}</main>")
    }

    /// Wiki fictif : une adresse → une page, ou une erreur réseau.
    struct Fake(Mutex<HashMap<String, Result<String, String>>>);

    impl Fake {
        fn set(&self, path: &str, page: Result<&str, &str>) {
            let page = page.map(str::to_owned).map_err(str::to_owned);
            self.0.lock().unwrap().insert(format!("{BASE_URL}/en/{path}"), page);
        }

        /// Un braquage, un kiosque sans porte et un bâtiment à porte par chemin donné.
        fn with(banks: &[&str]) -> Self {
            let wiki = Self(Mutex::new(HashMap::new()));
            let mut slugs = banks.to_vec();
            slugs.push("test_kiosk");
            wiki.set("robberies/", Ok(HEISTS));
            wiki.set("buildings/", Ok(&cards(&slugs)));
            wiki.set("robberies/test-vault/", Ok(VAULT));
            wiki.set("buildings/test_kiosk/", Ok(KIOSK));
            for slug in banks {
                wiki.set(&format!("buildings/{slug}/"), Ok(&bank(&format!("Test {slug}"))));
            }
            wiki
        }

        fn full() -> Self {
            Self::with(&["test_bank"])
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

    async fn slugs(db: &SqlitePool) -> Vec<String> {
        service::targets(db).await.unwrap().into_iter().map(|target| target.slug).collect()
    }

    #[tokio::test]
    async fn a_full_pass_saves_heists_and_buildings_with_locked_doors() {
        let (db, dir) = temp_db().await;
        let now = utc(2026, 12, 6, 4, 0, 0);
        let report = run(&db, &Fake::full(), Duration::ZERO, || now).await.unwrap();
        assert_eq!((report.read, report.saved, report.failed.len()), (5, 2, 0));
        assert_eq!(
            slugs(&db).await,
            ["robberies/test-vault", "buildings/test_bank"],
            "kiosque sans porte : pas une cible"
        );
        let targets = service::targets(&db).await.unwrap();
        let bank = &targets[1];
        assert_eq!(bank.url, "https://robrunwiki.com/en/buildings/test_bank/", "lien vers la page source");
        assert_eq!(bank.kit().count(&[Tool::MiniDrill]), 2);
        assert_eq!(bank.game_version.as_deref(), Some("0.9.1"), "version des pages de braquage");
        assert!(bank.version_from_heists, "et les crédits le disent");
        let vault = &targets[0];
        assert_eq!((vault.needs.clone(), vault.status), (vec!["Drill".to_owned()], Some(Availability::Available)));
        assert!(!vault.version_from_heists);
        let state = service::sync_state(&db).await.unwrap();
        assert_eq!((state.last_index_at, state.last_error), (Some(now), None));
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn an_unreadable_page_keeps_its_last_valid_version_and_nothing_is_erased() {
        let (db, dir) = temp_db().await;
        let first = utc(2026, 12, 6, 4, 0, 0);
        let wiki = Fake::full();
        run(&db, &wiki, Duration::ZERO, || first).await.unwrap();
        let before = service::targets(&db).await.unwrap();

        // Structure changée sur la banque, réseau coupé sur le braquage.
        wiki.set("buildings/test_bank/", Ok(&bank("Test test_bank").replace("<article", "<div")));
        wiki.set("robberies/test-vault/", Err("délai dépassé"));
        let later = utc(2026, 12, 7, 4, 0, 0);
        let report = run(&db, &wiki, Duration::ZERO, || later).await.unwrap();
        assert_eq!(report.failed, ["Test Vault", "Name test bank"]);
        assert_eq!(service::targets(&db).await.unwrap(), before, "dernières données valides gardées");
        let state = service::sync_state(&db).await.unwrap();
        assert_eq!(state.last_index_at, Some(later), "les index, eux, se lisent");
        assert_eq!(
            state.last_error.as_deref(),
            Some("2 page(s) illisible(s) : Test Vault, Name test bank"),
            "résumé court, sans l'erreur brute"
        );

        // Index illisible : rien n'est touché.
        wiki.set("robberies/", Ok("<main>Maintenance</main>"));
        let report = run(&db, &wiki, Duration::ZERO, || utc(2026, 12, 8, 4, 0, 0)).await.unwrap();
        assert_eq!((report.read, report.saved), (0, 0));
        let state = service::sync_state(&db).await.unwrap();
        assert_eq!((state.last_index_at, state.last_error.as_deref()), (Some(later), Some("index illisibles")));
        assert_eq!(service::targets(&db).await.unwrap(), before);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_known_target_coming_back_without_doors_is_a_failure_not_a_removal() {
        let (db, dir) = temp_db().await;
        let wiki = Fake::full();
        run(&db, &wiki, Duration::ZERO, || utc(2026, 12, 6, 4, 0, 0)).await.unwrap();
        // Les deux intitulés renommés : la page se lit, mais sans porte.
        let renamed =
            bank("Test test_bank").replace("Keys and locked rooms", "Doors").replace("Locked areas open with", "Doors");
        wiki.set("buildings/test_bank/", Ok(&renamed));
        for day in 7..10 {
            let report = run(&db, &wiki, Duration::ZERO, || utc(2026, 12, day, 4, 0, 0)).await.unwrap();
            assert_eq!((report.failed.clone(), report.removed), (vec!["Name test bank".to_owned()], 0));
        }
        assert_eq!(slugs(&db).await, ["robberies/test-vault", "buildings/test_bank"], "aucune cible retirée");
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn an_unreadable_index_card_is_a_failure() {
        let (db, dir) = temp_db().await;
        let wiki = Fake::full();
        run(&db, &wiki, Duration::ZERO, || utc(2026, 12, 6, 4, 0, 0)).await.unwrap();
        let broken = r#"<main><a class="location-card" href="/en/buildings/test_bank/"><p>?</p></a>
            <a class="location-card" href="/en/buildings/test_kiosk/"><h2>Test Kiosk</h2></a></main>"#;
        wiki.set("buildings/", Ok(broken));
        for day in 7..10 {
            let report = run(&db, &wiki, Duration::ZERO, || utc(2026, 12, day, 4, 0, 0)).await.unwrap();
            assert_eq!(report.failed, ["test_bank"]);
        }
        assert_eq!(slugs(&db).await.len(), 2, "carte illisible : la banque reste");
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_target_gone_from_the_wiki_is_removed_after_two_complete_passes() {
        let (db, dir) = temp_db().await;
        let wiki = Fake::with(&["b1", "b2", "b3", "b4"]);
        run(&db, &wiki, Duration::ZERO, || utc(2026, 12, 6, 4, 0, 0)).await.unwrap();
        assert_eq!(slugs(&db).await.len(), 5);
        wiki.set("buildings/", Ok(&cards(&["b1", "b2", "b3", "test_kiosk"])));
        let report = run(&db, &wiki, Duration::ZERO, || utc(2026, 12, 7, 4, 0, 0)).await.unwrap();
        assert_eq!(report.removed, 0, "une absence ne suffit pas");
        // Un passage partiel ne compte pas.
        wiki.set("robberies/test-vault/", Err("panne"));
        run(&db, &wiki, Duration::ZERO, || utc(2026, 12, 8, 4, 0, 0)).await.unwrap();
        assert_eq!(slugs(&db).await.len(), 5);
        wiki.set("robberies/test-vault/", Ok(VAULT));
        let report = run(&db, &wiki, Duration::ZERO, || utc(2026, 12, 9, 4, 0, 0)).await.unwrap();
        assert_eq!(report.removed, 1, "deuxième passage complet sans elle");
        assert!(!slugs(&db).await.contains(&"buildings/b4".to_owned()));
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_massive_drop_removes_nothing() {
        let (db, dir) = temp_db().await;
        let wiki = Fake::with(&["b1", "b2", "b3", "b4", "b5", "b6", "b7"]);
        run(&db, &wiki, Duration::ZERO, || utc(2026, 12, 6, 4, 0, 0)).await.unwrap();
        wiki.set("buildings/", Ok(&cards(&["b1", "b2", "b3", "b4", "test_kiosk"])));
        for day in 7..10 {
            let report = run(&db, &wiki, Duration::ZERO, || utc(2026, 12, day, 4, 0, 0)).await.unwrap();
            assert_eq!(report.removed, 0, "trois d'un coup : rien n'est retiré");
        }
        assert_eq!(slugs(&db).await.len(), 8);
        assert!(removal_allowed(2, 8) && removal_allowed(1, 4) && removal_allowed(0, 0));
        assert!(!removal_allowed(3, 100), "plus de deux");
        assert!(!removal_allowed(2, 7), "plus d'un quart");
        std::fs::remove_dir_all(dir).ok();
    }

    /// Wiki lent : chaque page prend une minute (horloge partagée).
    struct Slow<'a>(&'a Fake, &'a AtomicI8);

    impl Fetch for Slow<'_> {
        async fn get(&self, url: &str) -> Result<String> {
            self.1.fetch_add(1, Ordering::SeqCst);
            self.0.get(url).await
        }
    }

    // Production, 7 décembre : lecture notée « 00:11 », panneau encore vide à
    // 00:15. La lecture était datée de son début ; elle l'est de sa fin, et
    // les panneaux sont republiés à ce moment-là.
    #[tokio::test]
    async fn panels_are_refreshed_as_soon_as_a_pass_changes_the_data() {
        let (db, dir) = temp_db().await;
        let wiki = Fake::full();
        let refreshes = AtomicUsize::new(0);
        let refresh = || {
            refreshes.fetch_add(1, Ordering::SeqCst);
        };
        let day = |day| move || utc(2026, 12, day, 4, 0, 0);
        let report = pass(&db, &wiki, Duration::ZERO, day(6), refresh).await.unwrap();
        assert!(report.first && report.changed);
        assert_eq!(refreshes.load(Ordering::SeqCst), 1, "première lecture réussie : panneaux republiés");

        let report = pass(&db, &wiki, Duration::ZERO, day(7), refresh).await.unwrap();
        assert!(!report.first && !report.changed);
        assert_eq!(refreshes.load(Ordering::SeqCst), 1, "rien de changé : rien à republier");

        wiki.set("buildings/test_bank/", Ok(&bank("Test test_bank").replace("×2", "×3")));
        assert!(pass(&db, &wiki, Duration::ZERO, day(8), refresh).await.unwrap().changed);
        assert_eq!(refreshes.load(Ordering::SeqCst), 2, "matériel changé : republiés");

        wiki.set("robberies/", Ok("<main>Maintenance</main>"));
        pass(&db, &wiki, Duration::ZERO, day(9), refresh).await.unwrap();
        assert_eq!(refreshes.load(Ordering::SeqCst), 2, "index illisibles : données gardées, rien à republier");
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_first_pass_without_indexes_refreshes_nothing_and_the_pass_is_dated_when_it_ends() {
        let (db, dir) = temp_db().await;
        let wiki = Fake::full();
        wiki.set("buildings/", Err("panne"));
        let report = run(&db, &wiki, Duration::ZERO, || utc(2026, 12, 7, 0, 0, 0)).await.unwrap();
        assert!(!report.refresh_panels(), "aucune lecture réussie");

        wiki.set("buildings/", Ok(&cards(&["test_bank", "test_kiosk"])));
        let minutes = AtomicI8::new(11);
        let clock = || utc(2026, 12, 7, 0, minutes.load(Ordering::SeqCst), 0);
        let report = run(&db, &Slow(&wiki, &minutes), Duration::ZERO, clock).await.unwrap();
        assert!(report.first && report.refresh_panels());
        let state = service::sync_state(&db).await.unwrap();
        assert_eq!(state.last_index_at, Some(utc(2026, 12, 7, 0, 16, 0)), "cinq pages d'une minute : 00:16, pas 00:11");
        std::fs::remove_dir_all(dir).ok();
    }

    // Relecture : daté de sa fin, le passage suivant glissait d'un tick (30 min)
    // par jour. L'essai est daté de son début, la lecture réussie de sa fin.
    #[tokio::test]
    async fn the_schedule_follows_the_start_of_the_pass_and_does_not_drift() {
        let (db, dir) = temp_db().await;
        let wiki = Fake::full();
        let minutes = AtomicI8::new(0);
        let clock = || utc(2026, 12, 6, 4, minutes.load(Ordering::SeqCst), 0);
        run(&db, &Slow(&wiki, &minutes), Duration::ZERO, clock).await.unwrap();
        let state = service::sync_state(&db).await.unwrap();
        assert_eq!(state.last_attempt_at, Some(utc(2026, 12, 6, 4, 0, 0)), "essai : début du passage");
        assert_eq!(state.last_index_at, Some(utc(2026, 12, 6, 4, 5, 0)), "lecture réussie : fin du passage");
        assert!(due(&state, utc(2026, 12, 7, 4, 0, 0)), "dû 24 h après le début, pas au tick suivant");

        wiki.set("robberies/", Ok("<main>Maintenance</main>"));
        let minutes = AtomicI8::new(0);
        let clock = || utc(2026, 12, 7, 4, minutes.load(Ordering::SeqCst), 0);
        run(&db, &Slow(&wiki, &minutes), Duration::ZERO, clock).await.unwrap();
        let state = service::sync_state(&db).await.unwrap();
        assert_eq!(state.last_attempt_at, Some(utc(2026, 12, 7, 4, 0, 0)));
        assert!(due(&state, utc(2026, 12, 7, 10, 0, 0)), "échec : nouvel essai 6 h après le début");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_routine_publication_is_skipped_right_after_a_refresh_and_forced_every_six_hours() {
        assert_eq!(routine_publish(true, 0), None, "pass vient de republier les panneaux");
        assert_eq!(routine_publish(true, 5), None);
        assert_eq!(routine_publish(false, 0), Some(true), "premier tour : forcé");
        assert_eq!(routine_publish(false, 1), Some(false), "sinon : seulement si le rendu a changé");
        assert_eq!(routine_publish(false, FORCE_EVERY), Some(true), "un tour sur douze");
    }

    #[test]
    fn the_wiki_is_read_daily_and_retried_six_hours_after_a_failure() {
        let at = |hour| utc(2026, 12, 6, hour, 0, 0);
        assert!(due(&SyncState::default(), at(0)), "jamais lu");
        let ok = SyncState { last_attempt_at: Some(at(0)), last_index_at: Some(at(0)), ..SyncState::default() };
        assert!(!due(&ok, at(23)));
        assert!(due(&ok, utc(2026, 12, 7, 0, 0, 0)));
        let failed = SyncState { last_error: Some("x".into()), ..ok };
        assert!(!due(&failed, at(5)));
        assert!(due(&failed, at(6)));
    }

    #[test]
    fn only_the_wiki_itself_is_fetched_and_pages_are_size_capped() {
        let url = |raw: &str| reqwest::Url::parse(raw).unwrap();
        assert!(allowed_url(&url("https://robrunwiki.com/en/robberies/")));
        assert!(!allowed_url(&url("https://evil.example/en/robberies/")), "redirection ailleurs");
        assert!(!allowed_url(&url("https://robrunwiki.com.evil.example/")));
        assert!(!allowed_url(&url("http://robrunwiki.com/")), "HTTPS seulement");
        assert!(!allowed_url(&url("https://robrunwiki.com:8443/")));
        assert!(announced_too_big(Some(BODY_MAX as u64 + 1)));
        assert!(!announced_too_big(None) && !announced_too_big(Some(1000)));
        let mut body = Vec::new();
        append_capped(&mut body, &vec![b'a'; BODY_MAX - 1]).unwrap();
        append_capped(&mut body, b"b").unwrap();
        assert!(append_capped(&mut body, b"c").is_err(), "au-delà : refusé");
        assert_eq!(body.len(), BODY_MAX);
    }

    #[test]
    fn the_pass_summary_names_a_few_pages_only() {
        assert_eq!(summary(&[]), None);
        let names: Vec<String> = ["A", "B", "C", "D"].iter().map(|name| (*name).to_owned()).collect();
        assert_eq!(summary(&names).as_deref(), Some("4 page(s) illisible(s) : A, B, C, …"));
    }
}
