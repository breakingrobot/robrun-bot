//! Lecture des pages de ROB RUN Wiki. Le wiki n'a pas de source structurée
//! pour les braquages (son JSON-LD ne donne que la liste des pages, ses CSV ne
//! couvrent pas les portes) : le bot lit le HTML, en ne retenant que les faits
//! (noms, nombres, liens), jamais la mise en forme.
//!
//! Chaque fonction refuse une page dont la structure attendue a disparu
//! (titre, tableau, section des portes) plutôt que de rendre une fiche vide :
//! la synchronisation garde alors les dernières données valides.

use super::{Availability, Behind, Bring, Door, Kind};
use regex::Regex;
use std::sync::LazyLock;

/// Ligne de l'index des braquages (`/en/robberies/`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeistRow {
    /// `bank-vault`.
    pub slug: String,
    pub name: String,
    pub status: Option<Availability>,
    /// Ce qu'il faut pour commencer ; vide : rien.
    pub needs: Vec<String>,
}

/// Index lu : les lignes lisibles, et les noms (ou chemins) de celles qui ne
/// se lisent plus, comptées comme des échecs par la synchronisation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Index<T> {
    pub rows: Vec<T>,
    pub unreadable: Vec<String>,
}

/// Plus grand nombre lu (coffres, mini-perceuses, points) : au-delà, la page
/// est fausse ou piégée.
pub const COUNT_MAX: u32 = 999;

/// Bâtiment de l'index des lieux (`/en/buildings/`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildingRow {
    /// `city_bank`.
    pub slug: String,
    pub name: String,
}

/// Page d'un braquage ou d'un bâtiment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub name: String,
    pub category: Option<String>,
    pub location: Option<String>,
    pub district: Option<String>,
    pub status: Option<Availability>,
    /// Braquage : bâtiment lié (`city_bank`).
    pub building: Option<String>,
    pub doors: Vec<Door>,
    pub checked_on: Option<String>,
    pub game_version: Option<String>,
}

static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<[^>]*>").expect("regex valide"));
static ROW: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<tr\b[^>]*>\s*<th\b[^>]*scope="row"[^>]*>(.*?)</th>(.*?)</tr>"#).expect("regex valide")
});
static CELL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<td\b[^>]*>(.*?)</td>").expect("regex valide"));
static HEIST_LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"href="/en/robberies/([a-z0-9-]{1,80})/""#).expect("regex valide"));
static STATUS_CLASS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"robbery-compare-status ([a-z]+)"#).expect("regex valide"));
static CARD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<a\b[^>]*class="location-card"[^>]*href="/en/buildings/([A-Za-z0-9_-]{1,80})/"[^>]*>(.*?)</a>"#)
        .expect("regex valide")
});
static H1: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<h1\b[^>]*>(.*?)</h1>").expect("regex valide"));
static H2: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<h2\b[^>]*>(.*?)</h2>").expect("regex valide"));
static H3: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<h3\b[^>]*>(.*?)</h3>").expect("regex valide"));
static SMALL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<small\b[^>]*>(.*?)</small>").expect("regex valide"));
static EYEBROW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?s)class="eyebrow"[^>]*>(.*?)</div>"#).expect("regex valide"));
static DISTRICT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<b\b[^>]*>\s*District:\s*</b>([^<]*)").expect("regex valide"));
static LOCATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<strong\b[^>]*>\s*Location:\s*</strong>([^<]*)").expect("regex valide"));
static FIGCAPTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<figcaption\b[^>]*class="([a-z]+)""#).expect("regex valide"));
static RELATED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?s)class="robbery-related"(.*?)</nav>"#).expect("regex valide"));
static BUILDING_LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"href="/en/buildings/([A-Za-z0-9_-]{1,80})/""#).expect("regex valide"));
static CHECKED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)Data checked:\s*<time\b[^>]*datetime="(\d{4}-\d{2}-\d{2})"(.*?)</p>"#).expect("regex valide")
});
static REVIEWED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)Data reviewed:\s*<time\b[^>]*datetime="(\d{4}-\d{2}-\d{2})""#).expect("regex valide")
});
static VERSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"game version\s*([0-9]+(?:\.[0-9]+)+)").expect("regex valide"));
static ARTICLE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<article\b[^>]*>(.*?)</article>").expect("regex valide"));
static ITEM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<li\b[^>]*>\s*<b\b[^>]*>\s*(\d+)\s*</b>(.*?)</li>").expect("regex valide"));
static PARAGRAPH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<p\b[^>]*>(.*?)</p>").expect("regex valide"));
static TIMES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"×\s*(\d+)").expect("regex valide"));
static POINTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d+)\s+points?\s+per").expect("regex valide"));

/// Décode les entités HTML courantes (`&amp;`, `&#39;`, `&#x2019;`…).
fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let Some(end) = rest.find(';').filter(|end| *end <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|dec| dec.parse().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(ch) => {
                out.push(ch);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Texte d'un fragment HTML : balises retirées, entités décodées, espaces resserrés.
///
/// Tout texte venu du wiki passe ici, une seule fois avant l'enregistrement :
/// Markdown et mentions neutralisés, caractères invisibles retirés, adresses
/// nues coupées (`https:\u{200b}//…`) pour que Discord n'en fasse pas des liens.
fn text(html: &str) -> String {
    let plain = decode(&TAG.replace_all(html, " ")).split_whitespace().collect::<Vec<_>>().join(" ");
    neutralize(&plain)
}

/// Caractères de largeur nulle, que `accueil::escape` laisse passer.
fn zero_width(c: char) -> bool {
    matches!(c, '\u{200B}'..='\u{200D}' | '\u{2060}' | '\u{FEFF}' | '\u{00AD}')
}

/// Texte d'un lien masqué (`[texte](url)`) rendu inerte **sans barre
/// oblique** : Discord y affiche les échappements. Accepte un texte brut ou
/// déjà neutralisé (les barres sont retirées). Les marques Markdown sont
/// ôtées, `_` devient une espace, `<` et `@` sont coupés d'un espace sans
/// chasse (ni mention ni balise), les invisibles retirés, les URL nues cassées.
pub fn link_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' | '[' | ']' | '*' | '~' | '|' | '`' => {}
            c if zero_width(c) || crate::modules::page_publique::hidden_char(c, false) => {}
            '_' => out.push(' '),
            '<' | '@' => {
                out.push(c);
                out.push('\u{200B}');
            }
            c => out.push(c),
        }
    }
    let words: Vec<&str> = out.split(' ').filter(|w| !w.is_empty()).collect();
    words.join(" ").replace("://", ":\u{200B}//")
}

/// Texte distant rendu inoffensif dans un message Discord.
pub fn neutralize(text: &str) -> String {
    let visible: String = text.chars().filter(|&c| !zero_width(c)).collect();
    crate::modules::accueil::escape(&visible).replace("://", ":\u{200B}//")
}

/// Nombre lu, borné à [`COUNT_MAX`] (un nombre démesuré y est ramené).
fn read_count(digits: &str) -> Option<u32> {
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(digits.parse::<u32>().map_or(COUNT_MAX, |n| n.min(COUNT_MAX)))
}

/// Texte non vide, ou `None`.
fn some_text(html: &str) -> Option<String> {
    Some(text(html)).filter(|t| !t.is_empty())
}

/// Contenu de `<main>` : le reste (menus, pied de page) n'est pas lu.
fn main_of(html: &str) -> Option<&str> {
    let start = html.find("<main")?;
    let end = html[start..].find("</main>").map_or(html.len(), |end| start + end);
    Some(&html[start..end])
}

/// Index des braquages : le tableau comparatif « All robberies at a glance ».
pub fn heist_index(html: &str) -> Result<Index<HeistRow>, String> {
    const UNREADABLE: &str = "index des braquages illisible (tableau comparatif introuvable)";
    let main = main_of(html).ok_or(UNREADABLE)?;
    let start = main.find("robbery-compare").ok_or(UNREADABLE)?;
    let table = &main[start..main[start..].find("</table>").map_or(main.len(), |end| start + end)];
    let (mut rows, mut unreadable) = (Vec::new(), Vec::new());
    for row in ROW.captures_iter(table) {
        let name = text(&row[1]);
        let cells: Vec<&str> = CELL.captures_iter(&row[2]).filter_map(|c| c.get(1)).map(|m| m.as_str()).collect();
        // Lien vers la page ; puis où, ce qu'il faut, alerte, butin, statut.
        let slug = HEIST_LINK.captures(&row[1]).map(|c| c[1].to_owned());
        let Some(slug) = slug.filter(|_| !name.is_empty() && cells.len() >= 5) else {
            unreadable.push(if name.is_empty() { "ligne sans nom".to_owned() } else { name });
            continue;
        };
        let needs = text(cells[1])
            .split(',')
            .map(str::trim)
            .filter(|need| !need.is_empty() && *need != "—" && *need != "-")
            .map(str::to_owned)
            .collect();
        let status = STATUS_CLASS.captures(cells[4]).and_then(|c| Availability::from_class(&c[1]));
        rows.push(HeistRow { slug, name, status, needs });
    }
    if rows.is_empty() {
        return Err(UNREADABLE.to_owned());
    }
    Ok(Index { rows, unreadable })
}

/// Index des lieux : une carte par bâtiment.
pub fn building_index(html: &str) -> Result<Index<BuildingRow>, String> {
    const UNREADABLE: &str = "index des bâtiments illisible (aucune fiche de lieu)";
    let main = main_of(html).ok_or(UNREADABLE)?;
    let (mut rows, mut unreadable) = (Vec::new(), Vec::new());
    for card in CARD.captures_iter(main) {
        match H2.captures(&card[2]).and_then(|h2| some_text(&h2[1])) {
            Some(name) => rows.push(BuildingRow { slug: card[1].to_owned(), name }),
            None => unreadable.push(card[1].to_owned()),
        }
    }
    if rows.is_empty() {
        return Err(UNREADABLE.to_owned());
    }
    Ok(Index { rows, unreadable })
}

/// Une porte de la section « Keys and locked rooms ».
fn door(article: &str) -> Result<Door, String> {
    let heading = H3.captures(article).map(|h3| h3[1].to_owned()).unwrap_or_default();
    // « opens the vault » : le verbe est retiré, le reste se traduit à l'affichage.
    let opens = SMALL
        .captures(&heading)
        .and_then(|small| some_text(&small[1]))
        .map(|opens| opens.strip_prefix("opens ").map(str::to_owned).unwrap_or(opens));
    let opener = text(&SMALL.replace_all(&heading, " "));
    if opener.is_empty() {
        return Err("portes illisibles : une porte n'indique pas ce qui l'ouvre".to_owned());
    }
    let behind = ITEM
        .captures_iter(article)
        .filter_map(|item| Some(Behind { count: read_count(&item[1])?, what: some_text(&item[2])? }))
        .collect();
    let mut door = Door { opener, opens, behind, ..Door::default() };
    for paragraph in PARAGRAPH.captures_iter(article) {
        let line = text(&paragraph[1]);
        if let Some(rest) = line.strip_prefix("Bring:") {
            let item = rest.split(['×', '—']).next().unwrap_or_default().trim().to_owned();
            if item.is_empty() {
                continue;
            }
            let count = TIMES.captures(rest).and_then(|c| read_count(&c[1]));
            let points_per = POINTS.captures(rest).and_then(|c| read_count(&c[1]));
            door.bring.push(Bring { item, count, points_per });
        } else if let Some(rest) = line.strip_prefix("Inside:") {
            door.inside = rest
                .trim()
                .trim_end_matches('.')
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect();
        }
    }
    Ok(door)
}

/// Portes verrouillées d'une page. Le résumé du lieu (« Locked areas open
/// with: … ») sert de garde-fou : s'il annonce des portes que la section ne
/// donne plus, la page a changé de forme.
fn doors(main: &str) -> Result<Vec<Door>, String> {
    let announced = main.contains("Locked areas open with");
    let Some(start) = main.find("Keys and locked rooms") else {
        return if announced {
            Err("portes illisibles : section « Keys and locked rooms » introuvable".to_owned())
        } else {
            Ok(Vec::new())
        };
    };
    let section = &main[start..main[start..].find("</section>").map_or(main.len(), |end| start + end)];
    let doors = ARTICLE.captures_iter(section).map(|article| door(&article[1])).collect::<Result<Vec<_>, _>>()?;
    if doors.is_empty() {
        return Err("portes illisibles : la section ne liste aucune porte".to_owned());
    }
    Ok(doors)
}

/// Page d'un braquage ou d'un bâtiment.
pub fn page(html: &str, kind: Kind) -> Result<Page, String> {
    const NO_TITLE: &str = "page illisible : titre introuvable";
    let main = main_of(html).ok_or(NO_TITLE)?;
    let name = H1.captures(main).and_then(|h1| some_text(&h1[1])).ok_or(NO_TITLE)?;
    let checked = CHECKED.captures(main);
    let checked_on =
        checked.as_ref().map(|c| c[1].to_owned()).or_else(|| REVIEWED.captures(html).map(|c| c[1].to_owned()));
    let game_version = checked.and_then(|c| VERSION.captures(&c[2]).map(|v| v[1].to_owned()));
    let building = match kind {
        Kind::Heist => {
            RELATED.captures(main).and_then(|nav| BUILDING_LINK.captures(&nav[1]).map(|link| link[1].to_owned()))
        }
        Kind::Building => None,
    };
    Ok(Page {
        name,
        category: EYEBROW.captures(main).and_then(|c| some_text(&c[1])),
        location: LOCATION.captures(main).and_then(|c| some_text(&c[1])),
        district: DISTRICT.captures(main).and_then(|c| some_text(&c[1])),
        status: FIGCAPTION.captures(main).and_then(|c| Availability::from_class(&c[1])),
        building,
        doors: doors(main)?,
        checked_on,
        game_version,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Extraits FICTIFS écrits à la main : ils ne reprennent que la structure
    // utile (balises, classes, intitulés), avec des noms et des chiffres
    // inventés. Aucune page du wiki n'est copiée dans le dépôt.

    const HEIST_INDEX: &str = r#"<html><body><main id="main-content">
        <section class="robbery-compare"><table>
          <thead><tr><th>Target</th><th>Where</th><th>What you need</th><th>City alert</th><th>What you take</th><th>Status</th></tr></thead>
          <tbody>
            <tr data-x="1"><th scope="row"><a href="/en/robberies/test-vault/">Test Vault Job</a></th>
              <td>Test Bank, Uptown</td><td><a href="/en/items/drill_1/">Drill</a>, <a href="/x">test ID card</a></td>
              <td>Soon</td><td>Gold</td><td><span class="robbery-compare-status available">Available</span></td></tr>
            <tr><th scope="row"><a href="/en/robberies/test-event/">Test &amp; Event</a></th>
              <td>No data</td><td>—</td><td>No data</td><td>No data</td>
              <td><span class="robbery-compare-status limited">Limited data</span></td></tr>
            <tr><th scope="row"><a href="/en/robberies/test-car/">Test Car</a></th>
              <td>Hotel</td><td><a href="/x">Jammer (cannot be obtained)</a></td><td>?</td><td>Car</td>
              <td><span class="robbery-compare-status unavailable">Unavailable</span></td></tr>
          </tbody></table></section>
        </main></body></html>"#;

    const BUILDING_INDEX: &str = r#"<main><div class="location-grid">
        <a class="location-card" href="/en/buildings/test_bank/" data-type="Large Business"><div>01</div><h2>Test Bank</h2><p>A bank.</p></a>
        <a class="location-card" href="/en/buildings/test_shop/"><h2 class="t">Noble&#39;s Shop</h2></a>
        <a href="/en/buildings/not_a_card/">Ignored</a>
        </div></main>"#;

    const BUILDING: &str = r#"<html><main id="main-content">
        <header class="detail-head"><div><div class="eyebrow">Large Business</div><h1>Test Bank</h1><p class="lead">Text.</p></div></header>
        <div class="poi-facts"><div class="poi-top"><span><b>District:</b> Uptown</span><span><b>Special job:</b> Test</span></div>
        <p class="poi-summary">Some loot. Locked areas open with: Drill, ID Card Test Bank. More text.</p>
        <section><h2>Loot and prices</h2><table><tr><td>Gold</td><td>99 $</td></tr></table></section>
        <section><h2>Keys and locked rooms</h2><p>Intro.</p><div class="poi-keys">
          <article><h3><img src="/i.png" alt="">Drill<small>opens the vault</small></h3>
            <ul><li><b>2</b> large safes</li><li><b>7</b> deposit boxes</li></ul>
            <p>Bring: <a href="/en/items/mini_drill_1/">Mini Drill</a> ×2 — one per large safe.</p>
            <p><b>Inside:</b> <a href="/a">Gold Bar</a>, <a href="/b">Cash</a>.</p></article>
          <article class="k"><h3>ID Card Test Bank<small>opens the vault</small></h3>
            <p><b>Inside:</b> <a href="/a">Gold Bar</a>.</p><p class="poi-note">A note.</p></article>
          <article><h3>Room Key Test Bank (left)<small>opens a locked room</small></h3>
            <ul><li><b>1</b> computer to hack</li></ul>
            <p>Bring: <a href="/en/items/usb/">USB Hacking Tool</a> — 2 points per computer.</p></article>
        </div></section></div></main>
        <footer><span class="footer-updated">Data reviewed: <time datetime="2026-11-10">November 10, 2026</time></span></footer></html>"#;

    const HEIST: &str = r#"<main>
        <header class="robbery-detail-hero"><div><div class="eyebrow">Grand heist</div><h1>Test Vault Job</h1></div>
          <figure><figcaption class="available">Available now</figcaption></figure></header>
        <p class="data-checked">Data checked: <time datetime="2026-11-12">November 12, 2026</time> · game version 0.9.1 · <a href="/c">labels</a></p>
        <section class="robbery-objective"><p><strong>Location:</strong> Test Bank</p></section>
        <nav class="robbery-related"><a href="/en/barters/#x">Barter</a><a href="/en/buildings/test_bank/">Test Bank<b>→</b></a></nav>
        <div class="poi-facts"><span><b>District:</b> Uptown</span></div>
        </main>"#;

    #[test]
    fn the_heist_index_gives_each_heist_its_status_and_what_it_needs() {
        let index = heist_index(HEIST_INDEX).expect("index lisible");
        assert!(index.unreadable.is_empty());
        let rows = index.rows;
        assert_eq!(rows.len(), 3);
        assert_eq!(
            rows[0],
            HeistRow {
                slug: "test-vault".into(),
                name: "Test Vault Job".into(),
                status: Some(Availability::Available),
                needs: vec!["Drill".into(), "test ID card".into()],
            }
        );
        assert_eq!(rows[1].name, "Test & Event", "entités décodées");
        assert_eq!(rows[1].needs, Vec::<String>::new(), "« — » : rien à prévoir");
        assert_eq!(rows[1].status, Some(Availability::Limited));
        assert_eq!(rows[2].needs, ["Jammer (cannot be obtained)"]);
        assert_eq!(rows[2].status, Some(Availability::Unavailable));
    }

    #[test]
    fn the_building_index_lists_each_location_card() {
        let index = building_index(BUILDING_INDEX).expect("index lisible");
        assert!(index.unreadable.is_empty());
        assert_eq!(
            index.rows,
            [
                BuildingRow { slug: "test_bank".into(), name: "Test Bank".into() },
                BuildingRow { slug: "test_shop".into(), name: "Noble's Shop".into() },
            ]
        );
    }

    #[test]
    fn a_building_page_gives_each_locked_door_its_opener_and_what_to_bring() {
        let page = page(BUILDING, Kind::Building).expect("page lisible");
        assert_eq!(page.name, "Test Bank");
        assert_eq!(page.category.as_deref(), Some("Large Business"));
        assert_eq!(page.district.as_deref(), Some("Uptown"));
        assert_eq!(page.checked_on.as_deref(), Some("2026-11-10"), "date du pied de page à défaut");
        assert_eq!(page.game_version, None, "la page ne la donne pas");
        assert_eq!(page.doors.len(), 3);
        let drill = &page.doors[0];
        assert_eq!(drill.opener, "Drill");
        assert_eq!(drill.opens.as_deref(), Some("the vault"));
        assert_eq!(
            drill.behind,
            [Behind { count: 2, what: "large safes".into() }, Behind { count: 7, what: "deposit boxes".into() }]
        );
        assert_eq!(drill.bring, [Bring { item: "Mini Drill".into(), count: Some(2), points_per: None }]);
        assert_eq!(drill.inside, ["Gold Bar", "Cash"]);
        assert_eq!(page.doors[1].opener, "ID Card Test Bank");
        assert!(page.doors[1].bring.is_empty());
        let usb = &page.doors[2].bring[0];
        assert_eq!((usb.item.as_str(), usb.count, usb.points_per), ("USB Hacking Tool", None, Some(2)));
    }

    #[test]
    fn a_heist_page_gives_its_location_building_status_and_game_version() {
        let page = page(HEIST, Kind::Heist).expect("page lisible");
        assert_eq!(page.name, "Test Vault Job");
        assert_eq!(page.category.as_deref(), Some("Grand heist"));
        assert_eq!(page.location.as_deref(), Some("Test Bank"));
        assert_eq!(page.building.as_deref(), Some("test_bank"));
        assert_eq!(page.status, Some(Availability::Available));
        assert_eq!(page.checked_on.as_deref(), Some("2026-11-12"));
        assert_eq!(page.game_version.as_deref(), Some("0.9.1"));
        assert!(page.doors.is_empty(), "pas de porte : rien d'inventé");
    }

    #[test]
    fn a_page_whose_structure_changed_is_refused_rather_than_read_empty() {
        assert!(heist_index("<main><p>Nothing here</p></main>").unwrap_err().contains("braquages"));
        let no_rows = r#"<main><section class="robbery-compare"><table><tbody></tbody></table></section></main>"#;
        assert!(heist_index(no_rows).is_err(), "tableau vide : refusé");
        assert!(building_index("<main></main>").is_err());
        assert!(page("<html><body>Maintenance</body></html>", Kind::Building).unwrap_err().contains("titre"));
        // Le résumé annonce des portes, mais la section a changé de forme.
        let changed = BUILDING.replace("<article", "<div").replace("</article>", "</div>");
        assert!(page(&changed, Kind::Building).unwrap_err().contains("portes"));
        let renamed = BUILDING.replace("Keys and locked rooms", "Doors");
        assert!(page(&renamed, Kind::Building).is_err(), "résumé sans section : refusé");
        let no_opener = BUILDING.replace("ID Card Test Bank<small>", "<small>");
        assert!(page(&no_opener, Kind::Building).is_err(), "porte sans outil : refusée");
    }

    #[test]
    fn a_building_without_locked_doors_is_read_without_doors() {
        let plain = r#"<main><div class="eyebrow">Small Business</div><h1>Test Kiosk</h1>
            <p class="poi-summary">The most valuable finds here: Gum.</p></main>"#;
        let page = page(plain, Kind::Building).expect("page lisible");
        assert_eq!((page.name.as_str(), page.doors.len()), ("Test Kiosk", 0));
    }

    #[test]
    fn remote_text_is_neutralized_once_when_read() {
        let hostile = "[x](https://evil) @everyone &lt;@&amp;1&gt; **gras** voir https://evil.example\u{200b}";
        let index = heist_index(&HEIST_INDEX.replace("Test Vault Job", hostile)).expect("index lisible");
        assert_eq!(
            index.rows[0].name,
            "\\[x\\](https:\u{200b}//evil) \\@everyone \\<\\@&1> \\*\\*gras\\*\\* voir https:\u{200b}//evil.example",
            "Markdown, mentions, invisibles et URL nues neutralisés"
        );
        let page = page(&BUILDING.replace("Gold Bar</a>, ", "**Gold** @here</a>, "), Kind::Building).unwrap();
        assert_eq!(page.doors[0].inside[0], "\\*\\*Gold\\*\\* \\@here");
        assert_eq!(page.doors[0].bring[0].item, "Mini Drill", "texte ordinaire inchangé");
    }

    // Relecture #30, point 6 : dans le texte d'un lien masqué, Discord
    // affiche les barres obliques d'échappement.
    #[test]
    fn a_link_text_is_inert_without_any_backslash() {
        let hostile = neutralize("[x](https://evil) *a* ~~b~~ ||c|| `d` Joe_s <@&1> @everyone\u{200b}\u{2060}");
        let text = link_text(&hostile);
        assert!(!text.contains('\\'), "{text}");
        assert!(!text.contains(['[', ']', '*', '~', '|', '`', '_', '\u{2060}']), "{text}");
        assert_eq!(text, "x(https:\u{200b}//evil) a b c d Joe s <\u{200b}@\u{200b}&1> @\u{200b}everyone");
        assert_eq!(link_text("Convenience Store (n° 1)"), "Convenience Store (n° 1)", "texte ordinaire inchangé");
    }

    #[test]
    fn an_unreadable_index_line_or_card_is_counted_not_skipped() {
        let broken = HEIST_INDEX.replace(
            "<td>Hotel</td><td><a href=\"/x\">Jammer (cannot be obtained)</a></td><td>?</td><td>Car</td>",
            "<td>Hotel</td>",
        );
        let index = heist_index(&broken).expect("le reste se lit");
        assert_eq!(index.rows.len(), 2);
        assert_eq!(index.unreadable, ["Test Car"]);
        let no_link = HEIST_INDEX.replace("/en/robberies/test-event/", "/en/other/");
        assert_eq!(heist_index(&no_link).unwrap().unreadable, ["Test & Event"]);
        let long = format!("/en/robberies/{}/", "a".repeat(81));
        assert_eq!(heist_index(&HEIST_INDEX.replace("/en/robberies/test-car/", &long)).unwrap().unreadable.len(), 1);
        let no_title = BUILDING_INDEX.replace("<h2 class=\"t\">Noble&#39;s Shop</h2>", "<p>?</p>");
        let index = building_index(&no_title).expect("le reste se lit");
        assert_eq!((index.rows.len(), index.unreadable.clone()), (1, vec!["test_shop".to_owned()]));
    }

    #[test]
    fn counts_are_capped_when_read() {
        let huge = BUILDING.replace("<b>2</b> large safes", "<b>5000000000</b> large safes").replace("×2", "×99999");
        let page = page(&huge, Kind::Building).unwrap();
        assert_eq!(page.doors[0].behind[0].count, COUNT_MAX);
        assert_eq!(page.doors[0].bring[0].count, Some(COUNT_MAX));
    }
}
