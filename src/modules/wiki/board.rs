//! Panneau « Matériel par braquage » en Components V2, lisible d'abord sur
//! téléphone : un en-tête (légende des icônes, heure de mise à jour), les
//! braquages et événements dans un premier encadré, puis les bâtiments par
//! quartier, un bloc court par cible (nom lié à sa page, matériel dessous),
//! enfin les deux menus et les crédits en petit.
//!
//! Limites V2 : 4000 caractères pour tous les textes (comptés en octets, un
//! majorant) et 40 composants. Ce qui ne tient pas est annoncé (« … et N
//! autre(s) : `/encyclopedie wiki` »), jamais coupé en silence.

use super::{
    BASE_URL, Kind, Target,
    service::site_version,
    views::{self, COLOR, HEIST_COLOR, LEGEND},
};
use crate::{
    discord::components::{container, separator, text_display, text_displays},
    util::{format::V2_TEXT_LIMIT, time::DbTime},
};
use twilight_model::channel::message::Component;

/// Marge sous la limite V2 (séparateurs de lignes entre les textes).
const MARGIN: usize = 64;
/// Quartiers séparés au plus (un texte et un séparateur chacun) : au-delà,
/// ils partagent un texte pour rester sous 40 composants.
const DISTRICTS_SPLIT: usize = 8;
/// Quartier d'une cible qui n'en donne pas.
const NO_DISTRICT: &str = "Autres lieux";

fn more(n: usize) -> String {
    format!("-# … et {n} autre(s) : `/encyclopedie wiki`")
}

/// En-tête : titre, légende, heure de la dernière lecture réussie.
fn header(updated: Option<DbTime>) -> String {
    let mut text = format!("## 🔧 Matériel par braquage\n-# {LEGEND}");
    if let Some(at) = updated {
        text.push_str(&format!("\n-# Mis à jour <t:{}:R>", at.unix()));
    }
    text
}

/// Crédits de toutes les pages citées, en petit.
fn footer(targets: &[Target]) -> String {
    let version = site_version(targets);
    let dates: Vec<&str> = targets.iter().filter_map(|t| t.checked_on.as_deref()).collect();
    let from_heists = targets.iter().any(|t| t.kind == Kind::Building);
    let index = format!("{BASE_URL}/en/robberies/");
    format!("-# {}", views::linked_credits(&index, version.as_deref(), &dates, from_heists))
}

/// Blocs mis bout à bout dans `budget` octets ; rend le texte et le nombre
/// de blocs montrés. La place de la ligne « … et N autre(s) » est réservée.
fn pack(title: &str, blocks: &[String], budget: usize) -> (String, usize) {
    let mut text = title.to_owned();
    for (index, block) in blocks.iter().enumerate() {
        let after = blocks.len() - index - 1;
        let reserve = if after > 0 { more(after).len() + 1 } else { 0 };
        if text.len() + 1 + block.len() + reserve > budget {
            text.push('\n');
            text.push_str(&more(blocks.len() - index));
            return (text, index);
        }
        text.push('\n');
        text.push_str(block);
    }
    (text, blocks.len())
}

/// Bâtiments par quartier (ordre alphabétique, sans quartier à la fin),
/// perceuses d'abord dans chacun.
fn districts(targets: &[Target]) -> Vec<(String, Vec<&Target>)> {
    let mut groups: Vec<(String, Vec<&Target>)> = Vec::new();
    for target in targets.iter().filter(|t| t.kind == Kind::Building) {
        let district = target.district.clone().unwrap_or_else(|| NO_DISTRICT.to_owned());
        match groups.iter_mut().find(|(name, _)| *name == district) {
            Some((_, group)) => group.push(target),
            None => groups.push((district, vec![target])),
        }
    }
    groups.sort_by(|(a, _), (b, _)| (a == NO_DISTRICT).cmp(&(b == NO_DISTRICT)).then_with(|| a.cmp(b)));
    for (_, group) in &mut groups {
        group.sort_by(views::by_drills);
    }
    groups
}

/// Textes des bâtiments, un par quartier, dans `budget` octets : les
/// quartiers suivent tant qu'il reste de la place, la suite est annoncée.
fn building_sections(targets: &[Target], budget: usize) -> Vec<String> {
    let groups = districts(targets);
    let total: usize = groups.iter().map(|(_, group)| group.len()).sum();
    let mut left = budget;
    let mut shown = 0;
    let mut sections: Vec<String> = Vec::new();
    'districts: for (district, group) in &groups {
        let mut text = format!("**📍 {district}**");
        let mut any = false;
        for target in group {
            let block = views::target_block(target, &views::linked(target));
            let after = total - shown - 1;
            let reserve = if after > 0 { more(after).len() + 2 } else { 0 };
            let cost = block.len() + 1 + if any { 0 } else { text.len() + 2 };
            if cost + reserve > left {
                if any {
                    sections.push(text);
                }
                break 'districts;
            }
            left -= cost;
            text.push('\n');
            text.push_str(&block);
            any = true;
            shown += 1;
        }
        sections.push(text);
    }
    if shown < total {
        let line = more(total - shown);
        match sections.last_mut() {
            Some(last) => {
                last.push('\n');
                last.push_str(&line);
            }
            None => sections.push(line),
        }
    }
    sections
}

/// Panneau complet. `updated` : dernière lecture réussie du wiki.
pub fn panel(targets: &[Target], updated: Option<DbTime>) -> Vec<Component> {
    let header = header(updated);
    if targets.is_empty() {
        let text = format!("{header}\nPremière lecture de ROB RUN Wiki en cours : ce panneau se remplira tout seul.");
        return vec![text_display(text), text_display("-# Source : ROB RUN Wiki")];
    }
    let footer = footer(targets);
    let mut budget = V2_TEXT_LIMIT.saturating_sub(header.len() + footer.len() + MARGIN);
    let mut components = vec![text_display(header)];
    let heists: Vec<String> =
        targets.iter().filter(|t| t.kind == Kind::Heist).map(|t| views::target_block(t, &views::linked(t))).collect();
    if !heists.is_empty() {
        let (text, _) = pack("### 💰 Braquages et événements", &heists, budget);
        budget = budget.saturating_sub(text.len() + 1);
        components.push(container(Some(HEIST_COLOR), text_displays(&text)));
    }
    if targets.iter().any(|t| t.kind == Kind::Building) {
        const TITLE: &str = "### 🏢 Bâtiments";
        let sections = building_sections(targets, budget.saturating_sub(TITLE.len() + 1));
        let mut inner = text_displays(TITLE);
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
    components.extend(views::panel_components(targets));
    components.push(text_display(footer));
    components
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        discord::components::{v2_text, v2_usage},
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

    fn check_limits(components: &[Component]) {
        for component in components {
            twilight_validate::component::component_v2(component).unwrap_or_else(|e| panic!("composant : {e}"));
        }
        let (text, count) = v2_usage(components);
        assert!(text <= V2_TEXT_LIMIT && count <= V2_COMPONENT_LIMIT, "{text} octets, {count} composants");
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
        assert_eq!(block[1], "🔩 **1** · 🪛 **5** · 🔑 1", "{block:?}");
        assert_eq!(block[2], "-# 💾 2 pts · 2 portes");
        let police = text.find("🟢 **[Police Station]").unwrap();
        let block: Vec<&str> = text[police..].lines().take(3).collect();
        assert_eq!(block[1], "🎒 Drill, Keycard Police Station");
        assert!(block[2].starts_with("🟢 **[Museum]"), "lieu du même nom : pas répété");
        let cargo = text.find("🟢 **[Cargo Ship]").unwrap();
        assert_eq!(text[cargo..].lines().nth(2), Some("-# 📍 Harbor"));
        assert!(!text.contains("Mis à jour"), "sans lecture : pas d'heure");
        for line in text.lines() {
            assert!(line.matches(" · ").count() <= 4, "pas de longue chaîne : {line}");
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
        let components = panel(&[], None);
        check_limits(&components);
        assert!(v2_text(&components).contains("Première lecture de ROB RUN Wiki en cours"));
    }
}
