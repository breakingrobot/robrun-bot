//! Panneau « Matériel par braquage » en Components V2, lisible d'abord sur
//! téléphone : un en-tête (légende des icônes, heure de mise à jour), les
//! braquages et événements dans un premier encadré, puis les bâtiments par
//! quartier, un bloc court par cible (nom lié à sa page, matériel dessous),
//! enfin les deux menus et les crédits en petit.
//!
//! Limites V2 : 4000 caractères UTF-16 pour tous les textes (les sauts entre
//! deux textes ne comptent pas) et 40 composants. Les cibles montrées sont
//! choisies d'abord (braquages et événements, puis bâtiments à perceuse,
//! tous quartiers confondus), puis rangées par quartier. Ce qui ne tient pas
//! est annoncé après un séparateur (« … et N autre(s) : `/encyclopedie
//! wiki` »), jamais coupé en silence.

use super::{
    BASE_URL, Kind, Target,
    service::site_version,
    views::{self, COLOR, HEIST_COLOR},
};
use crate::{
    discord::components::{container, separator, text_display, text_displays},
    util::{
        format::{V2_TEXT_LIMIT, len16},
        time::DbTime,
    },
};
use twilight_model::channel::message::Component;

/// Quartiers séparés au plus (un texte et un séparateur chacun) : au-delà,
/// ils partagent un texte pour rester sous 40 composants.
const DISTRICTS_SPLIT: usize = 8;
/// Quartier d'une cible qui n'en donne pas.
const NO_DISTRICT: &str = "Autres lieux";
const HEISTS_TITLE: &str = "### 💰 Braquages et événements";
const BUILDINGS_TITLE: &str = "### 🏢 Bâtiments";

fn more(n: usize) -> String {
    format!("-# … et {n} autre(s) : `/encyclopedie wiki`")
}

/// En-tête : titre, légende des icônes montrées, heure de la dernière
/// lecture réussie.
fn header(targets: &[Target], updated: Option<DbTime>) -> String {
    let mut text = "## 🔧 Matériel par braquage".to_owned();
    let legend = views::legend(targets);
    if !legend.is_empty() {
        text.push_str(&format!("\n{legend}"));
    }
    if let Some(at) = updated {
        text.push_str(&format!("\n-# Mis à jour <t:{}:R>", at.unix()));
    }
    text
}

/// Crédits de toutes les pages citées, en petit.
fn footer(targets: &[Target]) -> String {
    let version = site_version(targets);
    let dates: Vec<&str> = targets.iter().filter_map(|t| t.checked_on.as_deref()).collect();
    // La version vient des pages des braquages : à préciser seulement si
    // aucune n'est citée.
    let from_heists = targets.iter().all(|t| t.kind == Kind::Building);
    let index = format!("{BASE_URL}/en/robberies/");
    format!("-# {}", views::linked_credits(&index, version.as_deref(), &dates, from_heists))
}

fn district(target: &Target) -> &str {
    target.district.as_deref().unwrap_or(NO_DISTRICT)
}

fn district_title(name: &str) -> String {
    format!("**📍 {name}**")
}

fn block(target: &Target) -> String {
    views::target_block(target, &views::linked(target))
}

/// Ordre de priorité : braquages et événements (ordre du wiki), puis
/// bâtiments, perceuses d'abord, tous quartiers confondus.
fn by_priority(targets: &[Target]) -> Vec<&Target> {
    let mut buildings: Vec<&Target> = targets.iter().filter(|t| t.kind == Kind::Building).collect();
    buildings.sort_by(views::by_drills);
    targets.iter().filter(|t| t.kind == Kind::Heist).chain(buildings).collect()
}

/// Cibles montrées dans `budget` caractères, par priorité, jusqu'à la
/// première qui ne tient pas ; la place de l'annonce de la suite est
/// réservée. Compte les titres (encadré, quartier) à leur première cible.
fn select(targets: &[Target], budget: usize) -> Vec<&Target> {
    let ordered = by_priority(targets);
    let reserve = len16(&more(ordered.len()));
    let mut used = 0;
    let mut shown: Vec<&Target> = Vec::new();
    for (index, target) in ordered.iter().enumerate() {
        let first_of = |kind: Kind| !shown.iter().any(|t| t.kind == kind);
        let mut cost = 1 + len16(&block(target));
        match target.kind {
            Kind::Heist if first_of(Kind::Heist) => cost += len16(HEISTS_TITLE),
            Kind::Building => {
                if first_of(Kind::Building) {
                    cost += len16(BUILDINGS_TITLE);
                }
                if !shown.iter().any(|t| t.kind == Kind::Building && district(t) == district(target)) {
                    // Titre du quartier, et l'écart avec le précédent s'ils partagent un texte.
                    cost += 2 + len16(&district_title(district(target)));
                }
            }
            Kind::Heist => {}
        }
        let last = index + 1 == ordered.len();
        if used + cost + if last { 0 } else { reserve } > budget {
            break;
        }
        used += cost;
        shown.push(target);
    }
    shown
}

/// Textes des bâtiments montrés, un par quartier (ordre alphabétique, sans
/// quartier à la fin), perceuses d'abord dans chacun.
fn building_sections(shown: &[&Target]) -> Vec<String> {
    let mut groups: Vec<(&str, Vec<&Target>)> = Vec::new();
    for target in shown.iter().filter(|t| t.kind == Kind::Building) {
        match groups.iter_mut().find(|(name, _)| *name == district(target)) {
            Some((_, group)) => group.push(target),
            None => groups.push((district(target), vec![target])),
        }
    }
    groups.sort_by(|(a, _), (b, _)| (*a == NO_DISTRICT).cmp(&(*b == NO_DISTRICT)).then_with(|| a.cmp(b)));
    groups
        .into_iter()
        .map(|(name, mut group)| {
            group.sort_by(views::by_drills);
            let mut lines = vec![district_title(name)];
            lines.extend(group.iter().map(|t| block(t)));
            lines.join("\n")
        })
        .collect()
}

/// Panneau complet. `updated` : dernière lecture réussie du wiki.
pub fn panel(targets: &[Target], updated: Option<DbTime>) -> Vec<Component> {
    if targets.is_empty() {
        let text = "## 🔧 Matériel par braquage\nPremière lecture de ROB RUN Wiki en cours : ce panneau se remplira tout \
                    seul.";
        return vec![text_display(text), text_display("-# Source : ROB RUN Wiki")];
    }
    let header = header(targets, updated);
    let footer = footer(targets);
    let shown = select(targets, V2_TEXT_LIMIT.saturating_sub(len16(&header) + len16(&footer)));
    let mut components = vec![text_display(header)];
    let heists: Vec<String> = shown.iter().filter(|t| t.kind == Kind::Heist).map(|t| block(t)).collect();
    if !heists.is_empty() {
        let text = format!("{HEISTS_TITLE}\n{}", heists.join("\n"));
        components.push(container(Some(HEIST_COLOR), text_displays(&text)));
    }
    let sections = building_sections(&shown);
    if !sections.is_empty() {
        let mut inner = text_displays(BUILDINGS_TITLE);
        if sections.len() <= DISTRICTS_SPLIT {
            for (index, section) in sections.iter().enumerate() {
                if index > 0 {
                    inner.push(separator());
                }
                inner.extend(text_displays(section));
            }
        } else {
            inner.extend(text_displays(&sections.join("\n\n")));
        }
        components.push(container(Some(COLOR), inner));
    }
    if shown.len() < targets.len() {
        components.push(separator());
        components.push(text_display(more(targets.len() - shown.len())));
    }
    components.extend(views::panel_components(targets));
    components.push(text_display(footer));
    components
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        discord::components::{v2_len16, v2_text, v2_usage},
        modules::wiki::{
            Availability, homonyms,
            tests::{door, target},
        },
        util::{
            format::{V2_COMPONENT_LIMIT, V2_TEXT_LIMIT},
            time::utc,
        },
    };

    /// Bâtiment réaliste : `doors` portes, la première à la perceuse.
    fn building(slug: &str, name: &str, district: &str, drill: bool) -> Target {
        let mut doors = vec![door(
            &format!("Room Key {name}"),
            &[(2, "large safes"), (1, "computer to hack")],
            &[("Mini Drill", Some(2), None), ("USB Hacking Tool", None, Some(2))],
        )];
        if drill {
            doors.insert(0, door("Drill", &[(3, "large safes")], &[("Mini Drill", Some(3), None)]));
        }
        let mut t = target(&format!("buildings/{slug}"), Kind::Building, name, doors);
        t.district = Some(district.to_owned());
        t
    }

    fn heist(slug: &str, name: &str, location: &str, needs: &[&str]) -> Target {
        let mut t = target(&format!("robberies/{slug}"), Kind::Heist, name, Vec::new());
        t.location = Some(location.to_owned());
        t.needs = needs.iter().map(|n| (*n).to_owned()).collect();
        t.status = Some(Availability::Available);
        t
    }

    /// Le wiki tel que vu en production : 7 braquages et événements, 21
    /// bâtiments dans trois quartiers, dont deux « Convenience Store » à Downtown.
    pub fn production() -> Vec<Target> {
        let mut targets = vec![
            heist("bank-gold-vault", "Bank Gold Vault", "Looty Bay Bank", &["Drill", "ID Card Looty Bay Bank"]),
            heist("police-station", "Police Station", "Police Station", &["Drill", "Keycard Police Station"]),
            heist("museum", "Museum", "Museum", &["Glass cutter"]),
            heist("car-showroom", "Car Showroom", "Car Showroom", &["Keycard Car Showroom"]),
            heist("cargo-ship", "Cargo Ship", "Harbor", &["Drill"]),
            heist("rusty-burgers-cafe", "Rusty Burgers Café", "Rusty Burgers Café", &["Hacker tip"]),
            heist("seasons-hotel", "Seasons Hotel", "Seasons Hotel", &["Jammer (cannot be obtained)"]),
        ];
        let buildings = [
            ("city_bank", "Looty Bay Bank", "Downtown", true),
            ("city_mini_market_east", "Convenience Store", "Downtown", false),
            ("city_mini_market_east_bridge", "Convenience Store", "Downtown", false),
            ("city_pharmacy", "Pharmacy", "Downtown", false),
            ("city_gun_shop_east", "Gun Shop", "Downtown", true),
            ("city_gun_shop_west", "Gun Shop", "Downtown", true),
            ("city_equipment_store_east", "Equipment Store", "Downtown", false),
            ("city_equipment_store_west", "Equipment Store", "Downtown", false),
            ("city_jewelry_east", "Jewelry Store", "Downtown", true),
            ("city_electronics", "Electronics Store", "Downtown", false),
            ("city_art_gallery", "Art Gallery", "Downtown", true),
            ("beach_pharmacy", "Pharmacy", "Sunny Beach", false),
            ("beach_cafe_pier", "Café", "Sunny Beach", false),
            ("beach_surf_shop", "Surf Shop", "Sunny Beach", false),
            ("beach_strip_club", "Strip Club", "Sunny Beach", true),
            ("beach_hotel", "Beach Hotel", "Sunny Beach", false),
            ("hill_gas_station", "Gas Station", "Pine Hills", false),
            ("hill_diner", "Diner", "Pine Hills", false),
            ("hill_motel", "Motel", "Pine Hills", false),
            ("hill_hardware", "Hardware Store", "Pine Hills", false),
            ("hill_mansion", "Mansion", "Pine Hills", true),
        ];
        targets.extend(buildings.iter().map(|(slug, name, district, drill)| building(slug, name, district, *drill)));
        targets[9].doors[0].opener = "Room Key Convenience Store (Downtown North)".into();
        homonyms::qualify(&mut targets);
        targets
    }

    /// `buildings` bâtiments répartis sur `districts` quartiers, `heists` braquages.
    pub fn many(buildings: usize, heists: usize, districts: usize) -> Vec<Target> {
        let mut targets: Vec<Target> = (0..heists)
            .map(|i| heist(&format!("heist-number-{i}"), &format!("Heist Number {i}"), "Somewhere", &["Drill"]))
            .collect();
        targets.extend((0..buildings).map(|i| {
            let district = format!("District {}", i % districts.max(1));
            building(&format!("city_building_number_{i}"), &format!("Building Number {i}"), &district, i % 3 == 0)
        }));
        targets
    }

    /// Plafond du panneau de production : 15 % de marge sous 4000. Les 25 %
    /// visés ne tiennent pas avec un lien par cible (les adresses font déjà
    /// 1462 caractères) : au-delà, deux messages.
    const PRODUCTION_MAX: usize = 3400;

    fn check_limits(components: &[Component]) {
        for component in components {
            twilight_validate::component::component_v2(component).unwrap_or_else(|e| panic!("composant : {e}"));
        }
        let (_, count) = v2_usage(components);
        let text = v2_len16(components);
        assert!(text <= V2_TEXT_LIMIT && count <= V2_COMPONENT_LIMIT, "{text} caractères, {count} composants");
    }

    /// Cibles montrées (leur lien est dans le texte) et nombre annoncé.
    fn shown_and_announced(text: &str, targets: &[Target]) -> (usize, usize) {
        let shown = targets.iter().filter(|t| text.contains(&format!("]({})", t.url))).count();
        let announced = text
            .lines()
            .filter_map(|line| line.strip_prefix("-# … et ")?.split(' ').next()?.parse::<usize>().ok())
            .sum();
        (shown, announced)
    }

    #[test]
    fn the_production_wiki_fits_whole_within_the_v2_limits() {
        let targets = production();
        let components = panel(&targets, Some(utc(2026, 12, 7, 0, 21, 0)));
        check_limits(&components);
        let text = v2_text(&components);
        assert_eq!(shown_and_announced(&text, &targets), (28, 0), "{text}");
        assert!(text.starts_with("## 🔧 Matériel par braquage\n-# 🔩 perceuse · 🪛 mini-perceuse"));
        assert!(text.contains(&format!("Mis à jour <t:{}:R>", utc(2026, 12, 7, 0, 21, 0).unix())));
        let heists = text.find("### 💰 Braquages et événements").unwrap();
        let buildings = text.find("### 🏢 Bâtiments").unwrap();
        assert!(heists < buildings, "braquages d'abord");
        let (downtown, beach) = (text.find("**📍 Downtown**").unwrap(), text.find("**📍 Sunny Beach**").unwrap());
        assert!(buildings < downtown && downtown < beach, "un en-tête par quartier, dans l'ordre");
        assert!(text.contains("Convenience Store (Downtown North)"), "{text}");
        let footer = text.lines().last().unwrap();
        assert!(footer.starts_with("-# Source : [ROB RUN Wiki](<https://robrunwiki.com/en/robberies/>)"), "{footer}");
        assert!(footer.contains("version du jeu 0.7.0") && footer.contains("vérifiées le 13/11/2026"));
        assert!(footer.ends_with("traduites, reformatées et totalisées par le bot"));
    }

    #[test]
    fn each_target_is_a_short_block_with_drills_standing_out() {
        let text = v2_text(&panel(&production(), None));
        let bank = text.find("**[Looty Bay Bank](https://robrunwiki.com/en/buildings/city_bank/)**").unwrap();
        let block: Vec<&str> = text[bank..].lines().take(3).collect();
        // Ligne courte : la clé USB et les portes la rejoignent.
        assert_eq!(block[1], "🔩 **1** 🪛 **5** 🔑 1 💾 2 🚪 2", "{block:?}");
        assert!(block[2].starts_with("**["), "deux lignes par bâtiment : {block:?}");
        let police = text.find("🟢 **[Police Station]").unwrap();
        let block: Vec<&str> = text[police..].lines().take(3).collect();
        assert_eq!(block[1], "🎒 Drill, Keycard Police Station");
        assert!(block[2].starts_with("🟢 **[Museum]"), "lieu du même nom : pas répété");
        let cargo = text.find("🟢 **[Cargo Ship]").unwrap();
        assert_eq!(text[cargo..].lines().nth(1), Some("🎒 Drill · 📍 Harbor"));
        assert!(!text.contains("Mis à jour"), "sans lecture : pas d'heure");
        for line in text.lines().filter(|line| !line.starts_with("-#")) {
            assert!(line.matches(" · ").count() <= 5, "pas de longue chaîne : {line}");
        }
    }

    #[test]
    fn many_targets_respect_the_limits_and_announce_the_cut() {
        for (buildings, heists, districts) in [(21, 7, 3), (40, 12, 5), (40, 12, 12), (0, 30, 1), (60, 0, 2)] {
            let targets = many(buildings, heists, districts);
            let components = panel(&targets, None);
            check_limits(&components);
            let text = v2_text(&components);
            let (shown, announced) = shown_and_announced(&text, &targets);
            assert_eq!(shown + announced, buildings + heists, "{buildings}+{heists} : {text}");
            if announced > 0 {
                assert!(text.contains("autre(s) : `/encyclopedie wiki`"));
            }
        }
    }

    #[test]
    fn each_text_is_escaped_once() {
        let mut targets = production();
        targets[8].name = crate::modules::wiki::parse::neutralize("Joe_s *Bar* @everyone");
        let mut shops = vec![building("city_shop_alpha", "Shop", "Downtown", false)];
        shops.push(building("city_shop_beta", "Shop", "Downtown", false));
        targets.extend(shops);
        homonyms::qualify(&mut targets);
        let text = v2_text(&panel(&targets, None));
        // Chaque nom est un lien masqué : inerte, sans barre oblique.
        assert!(text.contains("**[Joe s Bar @\u{200b}everyone]("), "{text}");
        assert!(text.contains("**[Shop (n° 1)](") && text.contains("**[Shop (n° 2)]("), "{text}");
        assert!(!text.contains('\\'), "aucune barre oblique : {text}");
    }

    #[test]
    fn an_empty_wiki_says_the_first_reading_is_on_its_way() {
        let components = panel(&[], Some(utc(2026, 12, 7, 0, 21, 0)));
        check_limits(&components);
        let text = v2_text(&components);
        assert!(text.contains("Première lecture de ROB RUN Wiki en cours"));
        assert!(!text.contains("Mis à jour"), "rien de lu : pas d'heure");
    }

    // Relecture #31, point 1 : de la marge sous les 4000 caractères UTF-16,
    // et six bâtiments de plus tiennent encore entiers.
    #[test]
    fn the_production_panel_leaves_room_and_six_more_buildings_fit_whole() {
        let at = Some(utc(2026, 12, 7, 0, 21, 0));
        let size = v2_len16(&panel(&production(), at));
        assert!(size <= PRODUCTION_MAX, "production : {size} caractères");
        let mut targets = production();
        for (slug, name, district) in [
            ("city_pawn_shop", "Pawn Shop", "Downtown"),
            ("city_barber", "Barber Shop", "Downtown"),
            ("beach_bakery", "Bakery", "Sunny Beach"),
            ("beach_bookstore", "Bookstore", "Sunny Beach"),
            ("hill_laundromat", "Laundromat", "Pine Hills"),
            ("hill_florist", "Florist", "Pine Hills"),
        ] {
            targets.push(building(slug, name, district, false));
        }
        homonyms::qualify(&mut targets);
        let components = panel(&targets, at);
        check_limits(&components);
        assert_eq!(shown_and_announced(&v2_text(&components), &targets), (34, 0));
    }

    // Point 2 : la coupe garde les perceuses, quel que soit le quartier, et
    // l'annonce vient après un séparateur, hors du dernier quartier.
    #[test]
    fn the_cut_keeps_drills_first_across_districts_and_is_announced_apart() {
        let mut targets: Vec<Target> =
            (0..45).map(|i| building(&format!("a_shop_{i}"), &format!("Shop {i}"), "Aaa", false)).collect();
        targets.extend((0..3).map(|i| building(&format!("z_vault_{i}"), &format!("Vault {i}"), "Zzz", true)));
        let components = panel(&targets, None);
        check_limits(&components);
        let text = v2_text(&components);
        let (shown, announced) = shown_and_announced(&text, &targets);
        assert!(announced > 0 && shown + announced == 48, "{shown} + {announced}");
        assert!(targets[45..].iter().all(|t| text.contains(&format!("]({})", t.url))), "perceuses gardées : {text}");
        assert!(text.find("**📍 Aaa**").unwrap() < text.find("**📍 Zzz**").unwrap(), "affichés par quartier");
        let more = components
            .iter()
            .position(|c| matches!(c, Component::TextDisplay(d) if d.content.starts_with("-# … et ")))
            .expect("annonce hors des encadrés");
        assert!(matches!(components[more - 1], Component::Separator(_)), "après un séparateur");
    }

    // Point 6 : la légende dit ce que montrent les blocs, noms anglais compris.
    #[test]
    fn the_legend_explains_every_icon_shown_with_the_english_names() {
        let mut targets = production();
        let mut odd = building("city_odd", "Odd Shop", "Downtown", false);
        odd.doors.push(door("Keycard Odd Shop", &[], &[("Crowbar", Some(1), None)]));
        targets.push(odd);
        let text = v2_text(&panel(&targets, None));
        let legend: Vec<&str> = text.lines().skip(1).take(2).collect();
        for icon in
            ["🔩 perceuse", "🪛 mini-perceuse", "🔑 clé", "🪪 carte", "💾 clé USB", "🧰 autre objet", "🎒", "🚪"]
        {
            assert!(legend[0].contains(icon), "{icon} : {legend:?}");
        }
        assert!(legend[1].starts_with("-# ") && legend[1].contains("carte = ID Card, Keycard"), "{legend:?}");
        let plain = v2_text(&panel(&production()[7..], None));
        assert!(!plain.lines().nth(1).unwrap().contains("🧰"), "pas d'autre objet : pas d'icône");
    }
}
