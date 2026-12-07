//! Cibles homonymes : le wiki a plusieurs magasins du même nom dans le même
//! quartier (deux « Convenience Store » à Downtown), que seul leur chemin
//! distingue (`city_mini_market_east`, `…_east_bridge`). Chacune reçoit un
//! qualificatif lisible : celui que le wiki donne à ses clés (« Room Key
//! Convenience Store (Downtown North) »), sinon des mots tirés du chemin
//! (« Est », « Pont », « Ouest »), sinon un numéro tiré du chemin. En tout
//! dernier recours, un numéro d'ordre partout (« n° 1 »), et le nom de la
//! page à part dans la fiche et l'encart.
//!
//! Le qualificatif est gardé **brut** et échappé une seule fois, au rendu
//! ([`Qualifier::markdown`]).

use super::{Target, Tool, comparable, parse, plain};

/// Mots des chemins du wiki, traduits pour le qualificatif.
const WORDS: &[(&str, &str)] = &[
    ("east", "Est"),
    ("west", "Ouest"),
    ("north", "Nord"),
    ("south", "Sud"),
    ("bridge", "Pont"),
    ("pier", "Jetée"),
    ("beach", "Plage"),
    ("harbor", "Port"),
    ("harbour", "Port"),
    ("port", "Port"),
    ("center", "Centre"),
    ("centre", "Centre"),
    ("central", "Centre"),
    ("downtown", "Centre-ville"),
    ("old", "Ancien"),
    ("new", "Nouveau"),
    ("upper", "Haut"),
    ("lower", "Bas"),
    ("hill", "Colline"),
    ("park", "Parc"),
    ("square", "Place"),
    ("river", "Rivière"),
    ("lake", "Lac"),
    ("island", "Île"),
    ("airport", "Aéroport"),
    ("main", "Principal"),
    ("small", "Petit"),
    ("big", "Grand"),
    ("large", "Grand"),
    // Dossiers : seulement si le groupe mêle un braquage et un bâtiment.
    ("robberies", "Braquage"),
    ("buildings", "Bâtiment"),
];

/// Dossiers du wiki : jamais un qualificatif dans un groupe d'un seul dossier.
const FOLDERS: &[&str] = &["robberies", "buildings"];

/// Familles d'objets qui portent le nom de leur bâtiment (« Room Key
/// Convenience Store (Downtown North) »), telles que [`Tool::of`] les lit.
const KEY_FAMILIES: &[&str] = &["room key", "safe key", "keycard", "id card"];

/// Mots qui désignent une salle, pas un lieu : « Room Key Gas Station (left) ».
const ROOM_WORDS: &[&str] =
    &["left", "right", "front", "back", "upstairs", "downstairs", "top", "bottom", "main", "side"];

/// Longueur au-delà de laquelle le qualificatif d'une clé n'est pas retenu.
const KEY_QUALIFIER_MAX: usize = 40;

/// Qualificatif d'un homonyme, brut (jamais échappé).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Qualifier {
    /// Texte lisible : « Downtown North », « Est », « n° 2 ».
    Readable(String),
    /// Dernier recours : un numéro partout, et le nom de la page (`path`)
    /// montré à part dans la fiche et l'encart ([`Target::full_label`]).
    Path { path: String, number: usize },
}

impl Qualifier {
    /// Pour un texte Markdown hors lien : échappé ici, une fois.
    pub fn markdown(&self) -> String {
        match self {
            Self::Readable(text) => parse::neutralize(text),
            Self::Path { number, .. } => format!("n° {number}"),
        }
    }

    /// Pour un menu ou l'autocomplétion, affichés tels quels.
    pub fn plain(&self) -> String {
        match self {
            Self::Readable(text) => text.clone(),
            Self::Path { number, .. } => format!("n° {number}"),
        }
    }
}

/// Mots d'un chemin : `buildings/city_mini_market_east` → buildings, city, mini, market, east.
fn tokens(slug: &str) -> Vec<String> {
    slug.split(['/', '_', '-']).filter(|t| !t.is_empty()).map(str::to_lowercase).collect()
}

fn word(token: &str) -> Option<&'static str> {
    WORDS.iter().find(|(english, _)| *english == token).map(|(_, french)| *french)
}

/// Qualificatif que le wiki donne lui-même aux objets d'une cible : « Room
/// Key Convenience Store (Downtown North) » → « Downtown North ». Il doit être
/// le même sur tous les objets qui en portent un (« (left) » et « (right) »
/// désignent des salles, pas le lieu).
fn wiki_qualifier(target: &Target) -> Option<String> {
    let wanted = format!("{} (", plain(&target.name).trim().to_ascii_lowercase());
    let district = target.district.as_deref().map(|d| comparable(&plain(d)));
    let items = target
        .doors
        .iter()
        .flat_map(|door| std::iter::once(&door.opener).chain(door.bring.iter().map(|bring| &bring.item)));
    let mut found: Option<String> = None;
    for item in items {
        let item = plain(item);
        let item = item.trim();
        // Minuscules ASCII : les positions d'octets restent celles de l'original.
        let Some(start) = item.to_ascii_lowercase().find(&wanted) else { continue };
        // Juste avant le nom : une famille d'objet, exactement (« Store »
        // ne prend pas la clé de « Convenience Store »).
        if !key_family(&item[..start]) {
            continue;
        }
        let Some(inner) = item[start + wanted.len()..].strip_suffix(')') else { continue };
        let inner = inner.trim();
        if inner.is_empty()
            || inner.contains(['(', ')'])
            || inner.chars().count() > KEY_QUALIFIER_MAX
            || room(inner)
            || district.as_deref() == Some(comparable(inner).as_str())
        {
            continue;
        }
        match &found {
            None => found = Some(inner.to_owned()),
            Some(seen) if seen.eq_ignore_ascii_case(inner) => {}
            Some(_) => return None,
        }
    }
    found
}

/// Le texte est-il exactement une famille d'objet à clé (« Room Key ») ?
fn key_family(prefix: &str) -> bool {
    let prefix = prefix.trim().to_lowercase();
    KEY_FAMILIES.contains(&prefix.as_str()) && Tool::of(&prefix) != Tool::Other
}

/// Qualificatif qui ne désigne qu'une salle ou un numéro : « left »,
/// « back side », « 2 », « Main 2 ».
fn room(inner: &str) -> bool {
    inner
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .all(|w| ROOM_WORDS.contains(&w.to_lowercase().as_str()) || w.chars().all(|c| c.is_ascii_digit()))
}

/// Mots connus du chemin de chaque membre, traduits. Les mots communs à tout
/// le groupe sont écartés, sauf pour un membre qui n'aurait plus rien : il
/// garde son dernier mot (`east` face à `east_bridge` : « Est »). Le dossier
/// (`buildings`) n'est un mot que si le groupe mêle les deux dossiers. Un membre
/// dont les mots contiennent ceux d'un autre ne garde que les siens
/// (`east_bridge` : « Pont »).
fn path_words(slugs: &[&str]) -> Vec<Option<String>> {
    // Le dossier ne distingue qu'un braquage d'un bâtiment.
    let folder = |slug: &str| slug.split('/').next().unwrap_or_default().to_owned();
    let mixed = slugs.iter().any(|slug| folder(slug) != folder(slugs[0]));
    let known: Vec<Vec<String>> = slugs
        .iter()
        .map(|slug| {
            let mut words: Vec<String> = tokens(slug)
                .into_iter()
                .filter(|t| word(t).is_some() && (mixed || !FOLDERS.contains(&t.as_str())))
                .collect();
            words.dedup();
            words
        })
        .collect();
    let common = |t: &String| known.iter().all(|other| other.contains(t));
    let own: Vec<Vec<String>> = known
        .iter()
        .map(|mine| {
            let rest: Vec<String> = mine.iter().filter(|t| !common(t)).cloned().collect();
            if rest.is_empty() { mine.last().cloned().into_iter().collect() } else { rest }
        })
        .collect();
    own.iter()
        .enumerate()
        .map(|(i, mine)| {
            let inner: Vec<&String> = own
                .iter()
                .enumerate()
                .filter(|(j, other)| *j != i && other.len() < mine.len() && other.iter().all(|t| mine.contains(t)))
                .flat_map(|(_, other)| other)
                .collect();
            let words: Vec<&str> = mine.iter().filter(|t| !inner.contains(t)).filter_map(|t| word(t)).collect();
            (!words.is_empty()).then(|| words.join(", "))
        })
        .collect()
}

/// Tous présents et deux à deux différents (sans tenir compte de la casse).
fn unique(labels: &[Option<String>]) -> Option<Vec<String>> {
    let labels: Vec<String> = labels.iter().cloned().collect::<Option<_>>()?;
    let keys: Vec<String> = labels.iter().map(|l| comparable(l)).collect();
    let distinct = keys.iter().enumerate().all(|(i, a)| !a.is_empty() && !keys[i + 1..].contains(a));
    distinct.then_some(labels)
}

/// Qualificatifs d'un groupe d'homonymes, dans l'ordre du groupe.
fn group_qualifiers(members: &[&Target]) -> Vec<Qualifier> {
    let slugs: Vec<&str> = members.iter().map(|t| t.slug.as_str()).collect();
    let words = path_words(&slugs);
    let readable = |labels: Vec<String>| labels.into_iter().map(Qualifier::Readable).collect();
    // 1. Le nom que le wiki donne aux clés, sinon les mots du chemin.
    let preferred: Vec<Option<String>> =
        members.iter().zip(&words).map(|(t, words)| wiki_qualifier(t).or_else(|| words.clone())).collect();
    if let Some(labels) = unique(&preferred).or_else(|| unique(&words)) {
        return readable(labels);
    }
    // 2. Un numéro tiré du chemin : « n° 2 ».
    let numbers: Vec<Option<String>> = slugs
        .iter()
        .map(|slug| {
            let all = tokens(slug);
            let mine: Vec<&String> =
                all.iter().filter(|t| !slugs.iter().all(|other| tokens(other).contains(t))).collect();
            (!mine.is_empty() && mine.iter().all(|t| t.bytes().all(|b| b.is_ascii_digit())))
                .then(|| format!("n° {}", mine.iter().map(|t| t.as_str()).collect::<Vec<_>>().join(" ")))
        })
        .collect();
    if let Some(labels) = unique(&numbers) {
        return readable(labels);
    }
    // 3. Un numéro d'ordre, avec le nom de la page (sans le dossier s'il
    // suffit) pour la fiche et l'encart.
    let pages: Vec<Option<String>> = slugs.iter().map(|slug| slug.rsplit('/').next().map(str::to_owned)).collect();
    let paths = unique(&pages).unwrap_or_else(|| slugs.iter().map(|slug| (*slug).to_owned()).collect());
    paths.into_iter().enumerate().map(|(i, path)| Qualifier::Path { path, number: i + 1 }).collect()
}

/// Donne un qualificatif aux cibles qui portent le même nom affiché dans le
/// même quartier ; les autres n'en ont pas.
pub fn qualify(targets: &mut [Target]) {
    let key = |t: &Target| (comparable(&t.name), t.district.as_deref().map(comparable));
    for target in targets.iter_mut() {
        target.qualifier = None;
    }
    let mut done = vec![false; targets.len()];
    for i in 0..targets.len() {
        if done[i] {
            continue;
        }
        let wanted = key(&targets[i]);
        let group: Vec<usize> = (i..targets.len()).filter(|&j| key(&targets[j]) == wanted).collect();
        for &j in &group {
            done[j] = true;
        }
        if group.len() < 2 {
            continue;
        }
        let members: Vec<&Target> = group.iter().map(|&j| &targets[j]).collect();
        let qualifiers = group_qualifiers(&members);
        for (&j, qualifier) in group.iter().zip(qualifiers) {
            targets[j].qualifier = Some(qualifier);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::wiki::{
        Kind,
        tests::{door, target},
    };

    fn labels(targets: &[Target]) -> Vec<String> {
        targets.iter().map(Target::plain_label).collect()
    }

    fn building(slug: &str, name: &str) -> Target {
        target(&format!("buildings/{slug}"), Kind::Building, name, Vec::new())
    }

    #[test]
    fn same_name_stores_in_the_same_district_get_a_readable_qualifier_from_their_path() {
        let mut targets = vec![
            building("city_mini_market_east", "Convenience Store"),
            building("city_mini_market_east_bridge", "Convenience Store"),
            building("city_mini_market_west", "Convenience Store"),
            building("city_cafe_east", "Café"),
            building("city_cafe_pier", "Café"),
            building("city_bank", "Looty Bay Bank"),
        ];
        qualify(&mut targets);
        assert_eq!(
            labels(&targets),
            [
                "Convenience Store (Est)",
                "Convenience Store (Pont)",
                "Convenience Store (Ouest)",
                "Café (Est)",
                "Café (Jetée)",
                "Looty Bay Bank",
            ]
        );
        assert_eq!(targets[5].qualifier, None, "nom unique : rien d'ajouté");
    }

    // Production, 7 décembre : seuls `…_east` et `…_east_bridge` sont à
    // Downtown (chemins tels qu'enregistrés dans WikiTarget). « east » est
    // alors commun aux deux : le magasin `…_east` n'avait plus aucun mot à lui
    // et le groupe tombait sur le chemin brut.
    #[test]
    fn the_real_downtown_pair_gets_est_and_pont() {
        let mut targets = vec![
            target("buildings/city_mini_market_east_bridge", Kind::Building, "Convenience Store", Vec::new()),
            target("buildings/city_mini_market_east", Kind::Building, "Convenience Store", Vec::new()),
            target("buildings/city_gun_shop_east", Kind::Building, "Gun Shop", Vec::new()),
            target("buildings/city_gun_shop_west", Kind::Building, "Gun Shop", Vec::new()),
        ];
        qualify(&mut targets);
        assert_eq!(
            labels(&targets),
            ["Convenience Store (Pont)", "Convenience Store (Est)", "Gun Shop (Est)", "Gun Shop (Ouest)"]
        );
    }

    #[test]
    fn homonyms_in_different_districts_stay_as_they_are() {
        let mut targets = vec![building("pharmacy_east", "Pharmacy"), building("pharmacy_west", "Pharmacy")];
        targets[1].district = Some("Sunny Beach".into());
        qualify(&mut targets);
        assert_eq!(labels(&targets), ["Pharmacy", "Pharmacy"], "le quartier les distingue déjà");
    }

    #[test]
    fn without_known_words_a_number_then_the_path_distinguishes_them() {
        let mut cottages = vec![building("cottage_1", "Cottage"), building("cottage_2", "Cottage")];
        qualify(&mut cottages);
        assert_eq!(labels(&cottages), ["Cottage (n° 1)", "Cottage (n° 2)"]);

        let mut shops = vec![building("shop_alpha", "Shop"), building("shop_beta_gamma", "Shop")];
        qualify(&mut shops);
        assert_eq!(labels(&shops), ["Shop (n° 1)", "Shop (n° 2)"], "menus et autocomplétion : jamais le chemin");
        assert_eq!(shops[0].label(), "Shop (n° 1)", "le numéro partout, la page à part");

        let mut mixed = vec![building("bank_vault", "Bank Vault")];
        mixed.push(target("robberies/bank-vault", Kind::Heist, "Bank Vault", Vec::new()));
        qualify(&mut mixed);
        assert_eq!(labels(&mixed), ["Bank Vault (Bâtiment)", "Bank Vault (Braquage)"]);
    }

    #[test]
    fn the_qualifier_the_wiki_gives_to_the_keys_is_preferred() {
        let keys = |slug: &str, keys: &[&str]| {
            let doors = keys.iter().map(|key| door(key, &[], &[])).collect();
            target(slug, Kind::Building, "Convenience Store", doors)
        };
        let mut targets = vec![
            keys(
                "buildings/city_mini_market_east_bridge",
                &[
                    "Drill",
                    "Room Key Convenience Store (Downtown North)",
                    "Safe Key Convenience Store (Downtown North)",
                ],
            ),
            keys("buildings/city_mini_market_east", &["Room Key Convenience Store"]),
        ];
        qualify(&mut targets);
        assert_eq!(labels(&targets), ["Convenience Store (Downtown North)", "Convenience Store (Est)"]);

        // Deux qualificatifs différents (salles gauche et droite) : pas un nom de lieu.
        let mut stations = vec![
            keys(
                "buildings/city_mini_market_east_bridge",
                &["Room Key Convenience Store (left)", "Room Key Convenience Store (right)"],
            ),
            keys("buildings/city_mini_market_east", &[]),
        ];
        qualify(&mut stations);
        assert_eq!(labels(&stations), ["Convenience Store (Pont)", "Convenience Store (Est)"]);

        // Le même qualificatif sur les deux : il ne les distingue pas, les chemins si.
        let mut same = vec![
            keys("buildings/city_mini_market_east_bridge", &["Room Key Convenience Store (Downtown)"]),
            keys("buildings/city_mini_market_east", &["Safe Key Convenience Store (Downtown)"]),
        ];
        qualify(&mut same);
        assert_eq!(labels(&same), ["Convenience Store (Pont)", "Convenience Store (Est)"]);

        // Texte du wiki neutralisé à la lecture : comparé brut, gardé brut.
        let escaped = crate::modules::wiki::parse::neutralize("Room Key Convenience Store (North_Side *2*)");
        let mut odd = vec![keys("buildings/a_east", &[&escaped]), keys("buildings/a_west", &[])];
        qualify(&mut odd);
        assert_eq!(labels(&odd)[0], "Convenience Store (North_Side *2*)");
        assert_eq!(odd[0].label(), "Convenience Store (North\\_Side \\*2\\*)", "échappé une fois, au rendu");
    }

    #[test]
    fn every_homonym_label_is_unique() {
        let mut targets: Vec<Target> = ["a_east", "a_east_bridge", "a_east_bridge_pier", "a_west", "a_x", "a_y"]
            .iter()
            .map(|slug| building(slug, "Store"))
            .collect();
        qualify(&mut targets);
        let mut seen = labels(&targets);
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 6, "{seen:?}");
    }
    // Relecture #30, point 1 : le dossier n'est pas un qualificatif, sauf si
    // le groupe mêle un braquage et un bâtiment.
    #[test]
    fn the_folder_is_never_a_qualifier_within_a_single_folder() {
        let mut targets = vec![
            building("city_mini_market", "Convenience Store"),
            building("city_mini_market_east", "Convenience Store"),
        ];
        qualify(&mut targets);
        assert_eq!(labels(&targets), ["Convenience Store (n° 1)", "Convenience Store (n° 2)"]);

        let mut heists = vec![
            target("robberies/bank", Kind::Heist, "Bank", Vec::new()),
            target("robberies/bank-east", Kind::Heist, "Bank", Vec::new()),
        ];
        qualify(&mut heists);
        assert_eq!(labels(&heists), ["Bank (n° 1)", "Bank (n° 2)"]);
    }

    fn keyed(slug: &str, name: &str, keys: &[&str]) -> Target {
        let doors = keys.iter().map(|key| door(key, &[], &[])).collect();
        target(&format!("buildings/{slug}"), Kind::Building, name, doors)
    }

    // Point 2 : avant le nom du bâtiment, exactement une famille d'objet.
    #[test]
    fn the_key_qualifier_needs_an_item_family_right_before_the_name() {
        let mut stores = vec![
            keyed("a_east", "Store", &["Room Key Convenience Store (Downtown North)"]),
            keyed("a_west", "Store", &[]),
        ];
        qualify(&mut stores);
        assert_eq!(labels(&stores), ["Store (Est)", "Store (Ouest)"]);

        for family in ["Room Key", "Safe Key", "Keycard", "ID Card"] {
            let mut stores = vec![
                keyed("a_east", "Store", &[&format!("{family} Store (Harbor Side)")]),
                keyed("a_west", "Store", &[]),
            ];
            qualify(&mut stores);
            assert_eq!(labels(&stores), ["Store (Harbor Side)", "Store (Ouest)"], "{family}");
        }
    }

    // Point 3 : salles, nombres, quartier et qualificatifs trop longs écartés.
    #[test]
    fn room_words_numbers_the_district_and_long_texts_are_not_key_qualifiers() {
        for inner in ["left", "Upstairs", "back side", "2", "Main 2", "Downtown", &"x".repeat(41)] {
            let mut stations = vec![
                keyed("hill_gas_station_east", "Gas Station", &[&format!("Room Key Gas Station ({inner})")]),
                keyed("hill_gas_station_west", "Gas Station", &[]),
            ];
            for station in &mut stations {
                station.district = Some("Downtown".into());
            }
            qualify(&mut stations);
            assert_eq!(labels(&stations), ["Gas Station (Est)", "Gas Station (Ouest)"], "{inner}");
        }
        // 40 caractères : encore accepté ; une salle à côté du lieu : ignorée.
        let forty = "y".repeat(40);
        let mut stations = vec![
            keyed(
                "hill_gas_station_east",
                "Gas Station",
                &["Room Key Gas Station (left)", &format!("Safe Key Gas Station ({forty})")],
            ),
            keyed("hill_gas_station_west", "Gas Station", &[]),
        ];
        qualify(&mut stations);
        assert_eq!(labels(&stations)[0], format!("Gas Station ({forty})"));
    }

    // Point 4 : le dernier recours est numéroté partout ; le nom de la page
    // n'est donné qu'à part (fiche, encart).
    #[test]
    fn the_last_resort_is_numbered_everywhere_and_names_its_page_apart() {
        let mut shops = vec![building("shop_alpha", "Shop"), building("shop_beta_gamma", "Shop")];
        qualify(&mut shops);
        assert_eq!(shops[0].label(), "Shop (n° 1)");
        assert_eq!(shops[0].plain_label(), "Shop (n° 1)");
        assert_eq!(shops[0].page(), Some("shop_alpha"));
        assert_eq!(shops[1].full_label(), "Shop (n° 2 · `shop_beta_gamma`)");
        let mut east = vec![building("a_east", "Shop"), building("a_west", "Shop")];
        qualify(&mut east);
        assert_eq!((east[0].page(), east[0].full_label()), (None, "Shop (Est)".to_owned()));
    }
}
