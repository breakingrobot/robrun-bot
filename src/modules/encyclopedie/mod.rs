//! Encyclopédie : fiches du jeu (objets revendables, trocs de Lenny, braquages
//! avec leur matériel, clés, cartes) et calculateurs (sac selon la notoriété,
//! années de prison, décodeurs, blanchiment, rentabilité).
//!
//! Chaque serveur a sa copie des fiches, amorcée avec les seules données sûres
//! de `docs/recherche-rob-run.md` et corrigeable depuis le site
//! (`encyclopedie.modifier`). Une donnée inconnue reste vide plutôt qu'inventée.
//!
//! Ce fichier tient les règles pures (saisie d'une fiche, barème, calculs) ;
//! la base, Discord et le site sont dans les sous-modules.

pub mod commands;
pub mod interactions;
pub mod seed;
pub mod service;
pub mod views;

use crate::modules::cycle::{JAIL_YEAR_COST, JAIL_YEARS_MAX, jail_years};

/// Nom d'une fiche.
pub const NAME_MAX: usize = 60;
/// Ce que Lenny demande pour un troc.
pub const GIVES_MAX: usize = 100;
/// Notes, source.
pub const NOTES_MAX: usize = 300;
pub const SOURCE_MAX: usize = 120;
/// Lien d'une carte.
pub const URL_MAX: usize = 300;
/// Matériel d'un braquage : objets, et longueur de chacun.
pub const MATERIAL_MAX: usize = 10;
pub const MATERIAL_ITEM_MAX: usize = 40;
/// Bornes des montants et durées saisis.
pub const PRICE_MAX: i64 = 1_000_000_000;
pub const DURATION_MAX_SECONDS: i64 = 24 * 3600;
/// Niveaux de notoriété.
pub const NOTORIETY_LEVELS: usize = 5;

/// Sorte de fiche.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Objet,
    Troc,
    Braquage,
    Cle,
    Carte,
}

impl Kind {
    pub const ALL: [Self; 5] = [Self::Braquage, Self::Objet, Self::Troc, Self::Cle, Self::Carte];

    pub fn code(self) -> &'static str {
        match self {
            Self::Objet => "objet",
            Self::Troc => "troc",
            Self::Braquage => "braquage",
            Self::Cle => "cle",
            Self::Carte => "carte",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.code().eq_ignore_ascii_case(code.trim()))
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Objet => "Objet",
            Self::Troc => "Troc de Lenny",
            Self::Braquage => "Braquage",
            Self::Cle => "Clé",
            Self::Carte => "Carte",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Self::Objet => "💵",
            Self::Troc => "🤝",
            Self::Braquage => "💰",
            Self::Cle => "🔑",
            Self::Carte => "🗺️",
        }
    }
}

/// Fiche saisie (création ou correction), avant ou après vérification.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FicheInput {
    pub kind: Option<Kind>,
    pub name: String,
    /// Prix de revente de base (notoriété 1) d'un objet, butin d'un braquage.
    pub price: Option<i64>,
    /// Braquage : temps pour tout ouvrir.
    pub duration_seconds: Option<i64>,
    /// Braquage : matériel nécessaire.
    pub material: Vec<String>,
    /// Troc : ce que Lenny demande en échange.
    pub gives: Option<String>,
    /// Carte : lien.
    pub url: Option<String>,
    pub notes: Option<String>,
    pub source: Option<String>,
}

/// Fiche vérifiée, prête à enregistrer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    pub kind: Kind,
    pub name: String,
    pub price: Option<i64>,
    pub duration_seconds: Option<i64>,
    pub material: Vec<String>,
    pub gives: Option<String>,
    pub url: Option<String>,
    pub notes: Option<String>,
    pub source: Option<String>,
}

/// Texte facultatif : espaces retirés, vide → `None`, longueur bornée.
fn optional_text(value: Option<&str>, max: usize, what: &str) -> Result<Option<String>, String> {
    let Some(text) = value.map(str::trim).filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    if text.chars().count() > max {
        return Err(format!("{what} : {max} caractères au plus."));
    }
    Ok(Some(text.to_owned()))
}

/// Vérifie une fiche. Seul le nom est obligatoire (et le lien d'une carte) :
/// ce qui n'est pas connu reste vide.
pub fn check_fiche(input: &FicheInput) -> Result<Checked, String> {
    let kind = input.kind.ok_or("Choisis la sorte de fiche.")?;
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > NAME_MAX {
        return Err(format!("Indique le nom ({NAME_MAX} caractères au plus)."));
    }
    if input.price.is_some_and(|p| !(0..=PRICE_MAX).contains(&p)) {
        return Err("Le montant va de 0 à 1 000 000 000 $.".to_owned());
    }
    if input.duration_seconds.is_some_and(|d| !(1..=DURATION_MAX_SECONDS).contains(&d)) {
        return Err("La durée va de 1 seconde à 24 heures.".to_owned());
    }
    let material: Vec<String> =
        input.material.iter().map(|m| m.trim()).filter(|m| !m.is_empty()).map(str::to_owned).collect();
    if material.len() > MATERIAL_MAX || material.iter().any(|m| m.chars().count() > MATERIAL_ITEM_MAX) {
        return Err(format!("Matériel : {MATERIAL_MAX} objets au plus, {MATERIAL_ITEM_MAX} caractères chacun."));
    }
    let url = optional_text(input.url.as_deref(), URL_MAX, "Lien")?;
    if let Some(url) = &url
        && !(url.starts_with("https://") || url.starts_with("http://"))
    {
        return Err("Le lien commence par https://.".to_owned());
    }
    if kind == Kind::Carte && url.is_none() {
        return Err("Une carte a besoin de son lien (https://…).".to_owned());
    }
    Ok(Checked {
        kind,
        name: name.to_owned(),
        price: input.price,
        duration_seconds: input.duration_seconds,
        material,
        gives: optional_text(input.gives.as_deref(), GIVES_MAX, "Échange")?,
        url,
        notes: optional_text(input.notes.as_deref(), NOTES_MAX, "Notes")?,
        source: optional_text(input.source.as_deref(), SOURCE_MAX, "Source")?,
    })
}

/// Barème des calculateurs, corrigeable depuis le site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bareme {
    /// Multiplicateur de revente des objets volés par niveau de notoriété, en %.
    pub stolen_percent: [i64; NOTORIETY_LEVELS],
    /// Multiplicateur du cargo par niveau de notoriété, en %.
    pub cargo_percent: [i64; NOTORIETY_LEVELS],
    /// Argent blanchi par heure au bureau nu.
    pub laundering_per_hour: i64,
    /// Défense retirée par un décodeur I, II, III.
    pub decoders: [i64; 3],
    /// Défense ajoutée par un fusible I, II, III.
    pub fuses: [i64; 3],
    /// Secondes pour poser un décodeur.
    pub decoder_seconds: i64,
}

impl Default for Bareme {
    /// Valeurs de `docs/recherche-rob-run.md` (relevé du 4 décembre 2026).
    fn default() -> Self {
        Self {
            stolen_percent: [100, 110, 120, 135, 150],
            cargo_percent: [100, 105, 110, 115, 125],
            laundering_per_hour: 162_000,
            decoders: [1, 3, 5],
            fuses: [1, 3, 5],
            decoder_seconds: 12,
        }
    }
}

/// Liste d'entiers stockée en texte (`100,110,120`).
pub fn format_list(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

/// Relit une liste stockée ; `None` si elle n'a pas la bonne longueur.
pub fn parse_list<const N: usize>(raw: &str) -> Option<[i64; N]> {
    let values: Vec<i64> = raw.split(',').map(|v| v.trim().parse().ok()).collect::<Option<_>>()?;
    values.try_into().ok()
}

/// Vérifie un barème saisi.
pub fn check_bareme(bareme: &Bareme) -> Result<(), String> {
    for (percents, what) in [(&bareme.stolen_percent, "objets volés"), (&bareme.cargo_percent, "cargo")] {
        if percents.iter().any(|p| !(1..=1000).contains(p)) {
            return Err(format!("Multiplicateurs ({what}) : de 1 à 1000 %."));
        }
    }
    if !(0..=PRICE_MAX).contains(&bareme.laundering_per_hour) {
        return Err("Le blanchiment par heure va de 0 à 1 000 000 000 $.".to_owned());
    }
    if bareme.decoders.iter().chain(&bareme.fuses).any(|v| !(1..=100).contains(v)) {
        return Err("Décodeurs et fusibles valent de 1 à 100.".to_owned());
    }
    if !(1..=600).contains(&bareme.decoder_seconds) {
        return Err("La pose d'un décodeur dure de 1 à 600 secondes.".to_owned());
    }
    Ok(())
}

/// Multiplicateur (en %) d'un niveau de notoriété (1 à 5, borné).
pub fn level_percent(percents: &[i64; NOTORIETY_LEVELS], level: i64) -> i64 {
    let index = (level.clamp(1, NOTORIETY_LEVELS as i64) - 1) as usize;
    percents[index]
}

/// Valeur de revente d'une ligne de sac : prix de base × quantité × multiplicateur.
pub fn bag_value(price: i64, quantity: i64, percent: i64) -> i64 {
    // Arrondi à l'unité la plus proche.
    (price.max(0) * quantity.max(0) * percent + 50) / 100
}

/// Années de prison pour l'argent détenu au wipe, et ce qui manque pour la suivante.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Jail {
    pub years: u32,
    /// `None` : plafond atteint.
    pub next_year_in: Option<i64>,
}

/// Même règle que le rappel « convertis ton argent » du cycle.
pub fn jail(money: i64) -> Jail {
    let years = jail_years(money);
    let next_year_in = (years < JAIL_YEARS_MAX).then(|| JAIL_YEAR_COST - money.max(0) % JAIL_YEAR_COST);
    Jail { years, next_year_in }
}

/// Défense d'un bâtiment : valeur nue plus les fusibles (nombre de I, II, III).
pub fn defense_total(base: i64, fuses: [i64; 3], bareme: &Bareme) -> i64 {
    base.max(0) + fuses.iter().zip(bareme.fuses).map(|(count, value)| count.max(&0) * value).sum::<i64>()
}

/// Décodeurs à poser pour faire tomber une défense.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecoderPlan {
    /// Nombre de décodeurs I, II, III.
    pub counts: [i64; 3],
    /// Défense retirée (au moins la défense visée).
    pub removed: i64,
    /// Temps de pose.
    pub seconds: i64,
}

/// Défense au-delà de laquelle le calcul est refusé (il serait trop long).
pub const DEFENSE_MAX: i64 = 2000;

/// Décodeurs en poche : `None` pour un palier, autant qu'il en faut.
#[cfg(test)]
pub const UNLIMITED: [Option<i64>; 3] = [None, None, None];

/// Le moins de décodeurs possible pour retirer `defense`, parmi ceux qu'on a
/// (palier à `None` : sans limite). À nombre égal : le moins de défense
/// perdue, puis les décodeurs les plus faibles (les forts sont rares).
/// `None` si ceux qu'on a ne suffisent pas, ou au-delà de [`DEFENSE_MAX`].
pub fn decoder_plan(defense: i64, available: [Option<i64>; 3], bareme: &Bareme) -> Option<DecoderPlan> {
    if defense > DEFENSE_MAX {
        return None;
    }
    let defense = defense.max(0);
    let values = bareme.decoders;
    let cap = |tier: usize| {
        let need = need_for(defense, values[tier]);
        available[tier].map_or(need, |owned| owned.clamp(0, need))
    };
    let mut best: Option<DecoderPlan> = None;
    for c3 in 0..=cap(2) {
        for c2 in 0..=cap(1) {
            let left = (defense - c3 * values[2] - c2 * values[1]).max(0);
            let c1 = need_for(left, values[0]);
            if c1 > cap(0) {
                continue;
            }
            let removed = c1 * values[0] + c2 * values[1] + c3 * values[2];
            let plan = DecoderPlan { counts: [c1, c2, c3], removed, seconds: (c1 + c2 + c3) * bareme.decoder_seconds };
            let key = |p: &DecoderPlan| (p.counts.iter().sum::<i64>(), p.removed, p.counts[2], p.counts[1]);
            if best.as_ref().is_none_or(|b| key(&plan) < key(b)) {
                best = Some(plan);
            }
        }
    }
    best
}

fn need_for(left: i64, value: i64) -> i64 {
    (left + value - 1) / value.max(1)
}

/// Minutes de blanchiment pour un montant (arrondi à la minute supérieure).
pub fn laundering_minutes(amount: i64, per_hour: i64) -> Option<i64> {
    (per_hour > 0).then(|| (amount.max(0) * 60 + per_hour - 1) / per_hour)
}

/// Rentabilité d'un braquage : dollars par minute pour le groupe, et par joueur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profit {
    pub per_minute: i64,
    pub per_player: i64,
}

/// `None` sans butin ou sans durée connus.
pub fn profit(loot: Option<i64>, seconds: Option<i64>, players: i64) -> Option<Profit> {
    let (loot, seconds) = (loot?, seconds.filter(|s| *s > 0)?);
    let players = players.clamp(1, 3);
    Some(Profit { per_minute: loot * 60 / seconds, per_player: loot / players })
}

/// Durée lisible : `6 min 18 s`, `45 s`, `1 h 05 min`.
pub fn duration_label(seconds: i64) -> String {
    let (hours, minutes, secs) = (seconds / 3600, seconds % 3600 / 60, seconds % 60);
    match (hours, minutes) {
        (0, 0) => format!("{secs} s"),
        (0, _) => format!("{minutes} min {secs:02} s"),
        _ => format!("{hours} h {minutes:02} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heist(name: &str) -> FicheInput {
        FicheInput { kind: Some(Kind::Braquage), name: name.to_owned(), ..Default::default() }
    }

    #[test]
    fn a_fiche_needs_only_a_name_and_unknown_data_stays_empty() {
        let checked = check_fiche(&heist("  Looty Bay Bank ")).unwrap();
        assert_eq!(checked.name, "Looty Bay Bank");
        assert_eq!((checked.price, checked.duration_seconds, checked.notes), (None, None, None));
        let blank = FicheInput { notes: Some("   ".to_owned()), material: vec![" ".to_owned()], ..heist("Banque") };
        let checked = check_fiche(&blank).unwrap();
        assert_eq!((checked.notes, checked.material.len()), (None, 0));
    }

    #[test]
    fn a_fiche_is_refused_with_a_message_that_says_what_to_fix() {
        let cases = [
            (FicheInput { kind: None, ..heist("Banque") }, "sorte"),
            (heist("  "), "nom"),
            (heist(&"x".repeat(NAME_MAX + 1)), "nom"),
            (FicheInput { price: Some(-1), ..heist("Banque") }, "montant"),
            (FicheInput { duration_seconds: Some(0), ..heist("Banque") }, "durée"),
            (FicheInput { material: vec!["x".repeat(41)], ..heist("Banque") }, "Matériel"),
            (FicheInput { material: vec!["Drill".to_owned(); 11], ..heist("Banque") }, "Matériel"),
            (FicheInput { kind: Some(Kind::Carte), ..heist("Carte") }, "lien"),
            (FicheInput { url: Some("javascript:alert(1)".to_owned()), ..heist("Banque") }, "https://"),
            (FicheInput { notes: Some("x".repeat(NOTES_MAX + 1)), ..heist("Banque") }, "Notes"),
        ];
        for (input, expected) in cases {
            let error = check_fiche(&input).unwrap_err();
            assert!(error.contains(expected), "{input:?} → {error}");
        }
        let map =
            FicheInput { url: Some("https://exemple.fr/carte".to_owned()), kind: Some(Kind::Carte), ..heist("Ville") };
        assert!(check_fiche(&map).is_ok());
    }

    #[test]
    fn kinds_read_back_from_their_code() {
        for kind in Kind::ALL {
            assert_eq!(Kind::from_code(kind.code()), Some(kind));
        }
        assert_eq!(Kind::from_code("inconnu"), None);
    }

    #[test]
    fn the_default_scale_follows_the_research_notes() {
        let bareme = Bareme::default();
        assert_eq!(level_percent(&bareme.stolen_percent, 4), 135);
        assert_eq!(level_percent(&bareme.cargo_percent, 5), 125);
        assert_eq!(level_percent(&bareme.stolen_percent, 9), 150, "niveau borné");
        assert_eq!(check_bareme(&bareme), Ok(()));
        let wrong = Bareme { decoder_seconds: 0, ..bareme };
        assert!(check_bareme(&wrong).unwrap_err().contains("décodeur"));
        let wrong = Bareme { stolen_percent: [100, 0, 120, 135, 150], ..bareme };
        assert!(check_bareme(&wrong).is_err());
    }

    #[test]
    fn stored_lists_round_trip_and_wrong_lengths_are_rejected() {
        assert_eq!(format_list(&[100, 110, 120]), "100,110,120");
        assert_eq!(parse_list::<3>("1, 3,5"), Some([1, 3, 5]));
        assert_eq!(parse_list::<3>("1,3"), None);
        assert_eq!(parse_list::<3>("1,x,5"), None);
    }

    #[test]
    fn a_bag_is_worth_more_with_notoriety() {
        // 3 objets à 1 000 $ au niveau 4 (×1,35).
        assert_eq!(bag_value(1000, 3, 135), 4050);
        assert_eq!(bag_value(333, 1, 110), 366);
        assert_eq!(bag_value(1000, -2, 135), 0);
    }

    #[test]
    fn jail_years_reuse_the_cycle_rule() {
        assert_eq!(jail(0), Jail { years: 0, next_year_in: Some(500_000) });
        assert_eq!(jail(3_250_000), Jail { years: 6, next_year_in: Some(250_000) });
        assert_eq!(jail(3_250_000).years, jail_years(3_250_000));
        assert_eq!(jail(40 * 500_000), Jail { years: 40, next_year_in: None });
        assert_eq!(jail(-10).years, 0);
    }

    #[test]
    fn fuses_add_to_the_bare_defense() {
        let bareme = Bareme::default();
        assert_eq!(defense_total(4, [1, 0, 2], &bareme), 4 + 1 + 10);
        assert_eq!(defense_total(4, [-3, 0, 0], &bareme), 4);
    }

    #[test]
    fn the_decoder_plan_uses_as_few_decoders_as_possible() {
        let bareme = Bareme::default();
        // 11 : trois décodeurs suffisent ; deux II et un III gardent un III de côté.
        let plan = decoder_plan(11, UNLIMITED, &bareme).unwrap();
        assert_eq!((plan.counts, plan.removed, plan.seconds), ([0, 2, 1], 11, 36));
        // 6 : à deux décodeurs, 3+3 ne perd rien (5+1 non plus, mais garde le III).
        assert_eq!(decoder_plan(6, UNLIMITED, &bareme).unwrap().counts, [0, 2, 0]);
        // Sans III : avec ce qu'on a.
        let plan = decoder_plan(11, [Some(5), Some(2), Some(0)], &bareme).unwrap();
        assert_eq!(plan.counts, [5, 2, 0]);
        assert_eq!(decoder_plan(11, [Some(1), Some(1), Some(1)], &bareme), None, "pas assez");
        assert_eq!(decoder_plan(0, UNLIMITED, &bareme).unwrap().counts, [0, 0, 0]);
        // Un palier laissé vide reste sans limite, même si un autre est rempli.
        assert_eq!(decoder_plan(11, [None, None, Some(1)], &bareme).unwrap().counts, [0, 2, 1]);
    }

    #[test]
    fn a_huge_defense_is_refused_instead_of_freezing_the_bot() {
        let extreme = Bareme { decoders: [1, 1, 1], ..Bareme::default() };
        assert_eq!(decoder_plan(DEFENSE_MAX + 1, UNLIMITED, &extreme), None);
        let started = std::time::Instant::now();
        assert!(decoder_plan(DEFENSE_MAX, UNLIMITED, &extreme).is_some());
        assert!(started.elapsed() < std::time::Duration::from_secs(1), "{:?}", started.elapsed());
    }

    #[test]
    fn laundering_time_and_amount() {
        assert_eq!(laundering_minutes(162_000, 162_000), Some(60));
        assert_eq!(laundering_minutes(1, 162_000), Some(1), "minute entamée");
        assert_eq!(laundering_minutes(1, 0), None);
    }

    #[test]
    fn profitability_needs_loot_and_time() {
        // Looty Bay Bank : 424 000 $ en 6 min 18 s.
        let bank = profit(Some(424_000), Some(378), 3).unwrap();
        assert_eq!(bank, Profit { per_minute: 67_301, per_player: 141_333 });
        assert_eq!(profit(Some(1000), None, 3), None);
        assert_eq!(profit(None, Some(60), 3), None);
        assert_eq!(profit(Some(900), Some(60), 9).unwrap().per_player, 300, "groupe de 3 au plus");
    }

    #[test]
    fn durations_read_like_the_research_table() {
        assert_eq!(duration_label(378), "6 min 18 s");
        assert_eq!(duration_label(45), "45 s");
        assert_eq!(duration_label(3900), "1 h 05 min");
    }
}
