//! Cibles homonymes : le wiki a plusieurs magasins du même nom dans le même
//! quartier (« Convenience Store · Downtown » ×3), que seul leur chemin
//! distingue (`city_mini_market_east`, `…_east_bridge`, `…_west`). Chacune
//! reçoit un qualificatif lisible tiré du chemin (« Est », « Pont »,
//! « Ouest »), sinon un numéro tiré du chemin, et le chemin en dernier recours.

use super::{Target, comparable};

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
    // Dossiers : un braquage et un bâtiment du même nom.
    ("robberies", "Braquage"),
    ("buildings", "Bâtiment"),
];

/// Mots d'un chemin : `buildings/city_mini_market_east` → buildings, city, mini, market, east.
fn tokens(slug: &str) -> Vec<String> {
    slug.split(['/', '_', '-']).filter(|t| !t.is_empty()).map(str::to_lowercase).collect()
}

fn word(token: &str) -> Option<&'static str> {
    WORDS.iter().find(|(english, _)| *english == token).map(|(_, french)| *french)
}

/// Qualificatifs d'un groupe d'homonymes, dans l'ordre du groupe (chemins
/// tous différents). Les mots communs à tout le groupe sont écartés ; un
/// membre dont les mots restants contiennent ceux d'un autre ne garde que les
/// siens (`east_bridge` face à `east` : « Pont »).
fn group_qualifiers(slugs: &[&str]) -> Vec<String> {
    let all: Vec<Vec<String>> = slugs.iter().map(|slug| tokens(slug)).collect();
    let distinct: Vec<Vec<String>> = all
        .iter()
        .map(|mine| mine.iter().filter(|t| !all.iter().all(|other| other.contains(t))).cloned().collect())
        .collect();
    let reduced: Vec<Vec<String>> = distinct
        .iter()
        .enumerate()
        .map(|(i, mine)| {
            let inner: Vec<&String> = distinct
                .iter()
                .enumerate()
                .filter(|(j, other)| *j != i && other.len() < mine.len() && other.iter().all(|t| mine.contains(t)))
                .flat_map(|(_, other)| other)
                .collect();
            mine.iter().filter(|t| !inner.contains(t)).cloned().collect()
        })
        .collect();
    let unique = |labels: &[String]| {
        labels.iter().enumerate().all(|(i, a)| !a.is_empty() && labels.iter().skip(i + 1).all(|b| b != a))
    };
    // 1. Des mots connus : « Est », « Pont », « Ouest ».
    let words: Option<Vec<String>> = reduced
        .iter()
        .map(|mine| mine.iter().map(|t| word(t)).collect::<Option<Vec<_>>>().map(|w| w.join(", ")))
        .collect();
    if let Some(words) = words.filter(|w| unique(w)) {
        return words;
    }
    // 2. Un numéro tiré du chemin : « n° 2 ».
    let numbers: Option<Vec<String>> = distinct
        .iter()
        .map(|mine| {
            (!mine.is_empty() && mine.iter().all(|t| t.bytes().all(|b| b.is_ascii_digit())))
                .then(|| format!("n° {}", mine.join(" ")))
        })
        .collect();
    if let Some(numbers) = numbers.filter(|n| unique(n)) {
        return numbers;
    }
    // 3. Le chemin lui-même, sans le dossier s'il suffit.
    let pages: Vec<String> = slugs.iter().map(|slug| slug.rsplit('/').next().unwrap_or(slug).to_owned()).collect();
    let paths = if unique(&pages) { pages } else { slugs.iter().map(|slug| (*slug).to_owned()).collect() };
    paths.iter().map(|path| super::parse::neutralize(path)).collect()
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
        let slugs: Vec<String> = group.iter().map(|&j| targets[j].slug.clone()).collect();
        let refs: Vec<&str> = slugs.iter().map(String::as_str).collect();
        for (&j, qualifier) in group.iter().zip(group_qualifiers(&refs)) {
            targets[j].qualifier = Some(qualifier);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::wiki::{Kind, plain, tests::target};

    fn labels(targets: &[Target]) -> Vec<String> {
        targets.iter().map(|t| plain(&t.label())).collect()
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
        assert_eq!(labels(&shops), ["Shop (shop_alpha)", "Shop (shop_beta_gamma)"], "dernier recours : le chemin");
        assert_eq!(shops[0].label(), "Shop (shop\\_alpha)", "échappé pour les embeds");

        let mut mixed = vec![building("bank_vault", "Bank Vault")];
        mixed.push(target("robberies/bank-vault", Kind::Heist, "Bank Vault", Vec::new()));
        qualify(&mut mixed);
        assert_eq!(labels(&mixed), ["Bank Vault (Bâtiment)", "Bank Vault (Braquage)"]);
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
}
