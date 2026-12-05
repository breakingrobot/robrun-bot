//! Fiches de départ, tirées de `docs/recherche-rob-run.md` seulement : les
//! braquages dont le tableau donne butin, temps et matériel, et les clés et
//! outils qu'il cite (sans prix : inconnu). Aucun troc ni aucune carte n'y est
//! documenté : ces sections partent vides, le staff les remplit depuis le site.

use super::Kind;
use jiff::civil::{Date, date};

/// Provenance affichée sur les fiches de départ.
pub const SOURCE: &str = "Relevé communautaire du 4 décembre 2026 (build du 20 novembre)";

/// Date du relevé des braquages (build du 20 novembre) ; barème : relevé du 4 décembre.
pub const HEISTS_CHECKED: Date = date(2026, 11, 20);
pub const BAREME_CHECKED: Date = date(2026, 12, 4);

/// Fiche de départ.
pub struct SeedFiche {
    pub kind: Kind,
    pub name: &'static str,
    pub price: Option<i64>,
    pub duration_seconds: Option<i64>,
    pub material: &'static [&'static str],
}

const fn heist(name: &'static str, loot: i64, seconds: i64, material: &'static [&'static str]) -> SeedFiche {
    SeedFiche { kind: Kind::Braquage, name, price: Some(loot), duration_seconds: Some(seconds), material }
}

const fn bare(kind: Kind, name: &'static str) -> SeedFiche {
    SeedFiche { kind, name, price: None, duration_seconds: None, material: &[] }
}

pub const FICHES: &[SeedFiche] = &[
    heist("Looty Bay Bank", 424_000, 6 * 60 + 18, &["ID Card", "Drill", "Mini Drill"]),
    heist("Police Station", 74_320, 3 * 60 + 2, &["Keycard", "ID Card", "Mini Drill"]),
    heist("Strip Club", 32_840, 2 * 60 + 11, &["Room Key", "Safe Key", "Mini Drill"]),
    heist("Grand Hotel", 30_956, 2 * 60 + 3, &["Keycard", "Mini Drill", "Jammer"]),
    heist("Cottage No. 3", 21_904, 2 * 60 + 14, &["Mini Drill"]),
    heist("Gas Station", 13_300, 3 * 60 + 15, &["Room Key", "Safe Key", "Mini Drill"]),
    heist("Cottage No. 5", 8_504, 60 + 14, &["Mini Drill"]),
    heist("Art Gallery", 5_300, 2 * 60, &["Keycard", "Mini Drill", "Glass Cutter"]),
    bare(Kind::Cle, "ID Card"),
    bare(Kind::Cle, "Keycard"),
    bare(Kind::Cle, "Room Key"),
    bare(Kind::Cle, "Safe Key"),
    bare(Kind::Objet, "Drill"),
    bare(Kind::Objet, "Mini Drill"),
    bare(Kind::Objet, "Jammer"),
    bare(Kind::Objet, "Glass Cutter"),
];
