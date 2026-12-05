//! Districts de la carte : en jeu, un emplacement se lit « Fall Rock T2 ·
//! colonie 12 », un district nommé avec son niveau (T1 à T3) et un numéro de
//! colonie. Les noms ne sont pas documentés : chaque serveur Discord tient son
//! référentiel, alimenté au fil des déclarations (un nom nouveau saisi avec son
//! niveau s'y ajoute) et corrigé par le staff (`raid.districts`).
//!
//! Ce fichier tient les règles pures (saisie, niveau, libellés) ; la base est
//! dans `service.rs`. Les bases d'équipe et les cibles s'en servent.

pub mod service;

/// Nom d'un district : 40 caractères au plus.
pub const NAME_MAX: usize = 40;
/// Saisie d'un district : le nom, suivi au besoin de son niveau (« Fall Rock T2 »).
pub const TYPED_MAX: u16 = NAME_MAX as u16 + 3;
/// Niveaux d'un district : T1 à T3.
pub const TIER_MAX: i64 = 3;

/// District saisi : nom, et niveau s'il a été précisé.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Input {
    pub name: String,
    pub tier: Option<i64>,
}

/// District du référentiel d'un serveur.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Named {
    pub id: String,
    pub name: String,
    pub tier: i64,
}

impl Named {
    /// « Fall Rock T2 ».
    pub fn label(&self) -> String {
        label(&self.name, self.tier)
    }
}

/// « T2 ».
pub fn tier_label(tier: i64) -> String {
    format!("T{tier}")
}

/// « Fall Rock T2 ».
pub fn label(name: &str, tier: i64) -> String {
    format!("{name} {}", tier_label(tier))
}

/// Niveau écrit en fin de nom : « T2 » ou « t2 », rien d'autre (comme sur le site).
fn read_tier(raw: &str) -> Option<i64> {
    match raw.strip_prefix(['T', 't'])?.as_bytes() {
        [digit @ b'1'..=b'3'] => Some(i64::from(digit - b'0')),
        _ => None,
    }
}

/// Caractère permis dans un nom : lettre, chiffre, espace, tiret, apostrophe. Rien qui
/// se lise comme du Markdown ou une mention sur Discord.
fn name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, ' ' | '-' | '\'' | '’')
}

/// Clé de recherche d'un nom : minuscules, espaces réduits (« fall rock »).
pub fn key(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

pub const TIER_RANGE: &str = "Le niveau d'un district va de T1 à T3.";
pub const NAME_CHARS: &str =
    "Le nom d'un district ne contient que des lettres, des chiffres, des espaces, des tirets et des apostrophes.";

/// District absent ou trop long.
pub fn missing() -> String {
    format!(
        "Indique le district tel qu'il s'affiche en jeu, par exemple « Fall Rock T2 » ({NAME_MAX} caractères au plus)."
    )
}

/// Vérifie la saisie d'un district : « Fall Rock T2 » (le niveau en fin de nom,
/// tel que l'autocomplétion le propose), ou « Fall Rock » avec `tier` à part.
pub fn parse(raw: &str, tier: Option<i64>) -> Result<Input, String> {
    if tier.is_some_and(|tier| !(1..=TIER_MAX).contains(&tier)) {
        return Err(TIER_RANGE.to_owned());
    }
    let words: Vec<&str> = raw.split_whitespace().collect();
    let (words, written) = match words.split_last() {
        Some((last, rest)) if !rest.is_empty() && read_tier(last).is_some() => (rest.to_vec(), read_tier(last)),
        _ => (words, None),
    };
    let name = words.join(" ");
    if name.is_empty() || name.chars().count() > NAME_MAX {
        return Err(missing());
    }
    if !name.chars().all(name_char) {
        return Err(NAME_CHARS.to_owned());
    }
    if let (Some(written), Some(tier)) = (written, tier)
        && written != tier
    {
        return Err(format!(
            "Deux niveaux pour « {name} » : {} dans le nom, {} à part. Garde le bon.",
            tier_label(written),
            tier_label(tier)
        ));
    }
    Ok(Input { name, tier: written.or(tier) })
}

/// Niveau retenu pour un district saisi : celui du référentiel s'il est connu
/// (un niveau différent est signalé, jamais pris), sinon celui de la saisie,
/// obligatoire pour un nom nouveau.
pub fn settle(input: &Input, known: Option<&Named>) -> Result<i64, String> {
    match (known, input.tier) {
        (Some(known), Some(tier)) if tier != known.tier => Err(format!(
            "{} est un district {}, pas {} : laisse le niveau vide, ou demande au staff de corriger le district \
             (`/raid district`).",
            known.name,
            tier_label(known.tier),
            tier_label(tier)
        )),
        (Some(known), _) => Ok(known.tier),
        (None, Some(tier)) => Ok(tier),
        (None, None) => Err(format!(
            "« {} » est un nouveau district : précise son niveau (T1, T2 ou T3), par exemple « {} ».",
            input.name,
            label(&input.name, 2)
        )),
    }
}

/// Emplacement lisible : « Fall Rock T2 · colonie 12 ». Une ligne d'avant les
/// districts nommés (district numéroté) reste lisible : « District 3 · colonie 12 ».
pub fn place(district: Option<(&str, i64)>, legacy: i64, colony: i64) -> String {
    match district {
        Some((name, tier)) => format!("{} · colonie {colony}", label(name, tier)),
        None => format!("District {legacy} · colonie {colony}"),
    }
}

/// Court, pour un titre de fil : « Fall Rock T2 C12 », « D3 C12 » pour une ancienne ligne.
pub fn short_place(district: Option<(&str, i64)>, legacy: i64, colony: i64) -> String {
    match district {
        Some((name, tier)) => format!("{} C{colony}", label(name, tier)),
        None => format!("D{legacy} C{colony}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str, tier: i64) -> Named {
        Named { id: "d1".to_owned(), name: name.to_owned(), tier }
    }

    #[test]
    fn a_district_is_typed_with_its_tier_at_the_end_or_apart() {
        let typed = Input { name: "Fall Rock".to_owned(), tier: Some(2) };
        assert_eq!(parse("  Fall   Rock T2 ", None), Ok(typed.clone()));
        assert_eq!(parse("Fall Rock t2", None), Ok(typed.clone()));
        assert_eq!(parse("Fall Rock", Some(2)), Ok(typed.clone()));
        assert_eq!(parse("Fall Rock T2", Some(2)), Ok(typed));
        assert_eq!(parse("Fall Rock", None), Ok(Input { name: "Fall Rock".to_owned(), tier: None }));
        // Un nom d'un seul mot n'est pas pris pour un niveau.
        assert_eq!(parse("T2", None), Ok(Input { name: "T2".to_owned(), tier: None }));
        assert_eq!(parse("Fall Rock T4", None).unwrap().name, "Fall Rock T4", "T4 n'est pas un niveau");
        // Comme sur le site : seul « T » suivi de 1 à 3 est un niveau.
        assert_eq!(parse("Fall Rock 2", None).unwrap(), Input { name: "Fall Rock 2".to_owned(), tier: None });
        assert_eq!(parse("Fall Rock 02", None).unwrap().name, "Fall Rock 02");
        assert_eq!(parse("Fall Rock T02", None).unwrap().name, "Fall Rock T02");
    }

    #[test]
    fn a_district_name_keeps_to_letters_digits_spaces_dashes_and_apostrophes() {
        assert_eq!(parse("Saint-Ouen d'Été T1", None).unwrap().name, "Saint-Ouen d'Été");
        assert_eq!(parse("Rock’s End 7", Some(3)).unwrap().name, "Rock’s End 7");
        for raw in ["Fall *Rock*", "Fall_Rock", "@everyone", "Fall `Rock`", "[Fall](https://x.y)", "Fall|Rock"] {
            assert_eq!(parse(raw, Some(2)), Err(NAME_CHARS.to_owned()), "{raw}");
        }
    }

    #[test]
    fn a_district_input_says_what_is_wrong() {
        assert!(parse("   ", None).unwrap_err().contains("Fall Rock T2"));
        assert!(parse(&"x".repeat(NAME_MAX + 1), None).is_err());
        assert_eq!(parse("Fall Rock", Some(4)).unwrap_err(), TIER_RANGE);
        assert_eq!(
            parse("Fall Rock T2", Some(3)).unwrap_err(),
            "Deux niveaux pour « Fall Rock » : T2 dans le nom, T3 à part. Garde le bon."
        );
    }

    #[test]
    fn a_known_district_keeps_its_tier_a_new_one_needs_it() {
        let rock = named("Fall Rock", 2);
        let bare = Input { name: "fall rock".to_owned(), tier: None };
        assert_eq!(settle(&bare, Some(&rock)), Ok(2), "le niveau connu n'est pas redemandé");
        assert_eq!(settle(&Input { tier: Some(2), ..bare.clone() }, Some(&rock)), Ok(2));
        let wrong = settle(&Input { tier: Some(3), ..bare.clone() }, Some(&rock)).unwrap_err();
        assert!(wrong.starts_with("Fall Rock est un district T2, pas T3"), "{wrong}");
        assert_eq!(settle(&Input { tier: Some(1), ..bare.clone() }, None), Ok(1));
        assert_eq!(
            settle(&Input { name: "Iron Gate".to_owned(), tier: None }, None).unwrap_err(),
            "« Iron Gate » est un nouveau district : précise son niveau (T1, T2 ou T3), par exemple « Iron Gate T2 »."
        );
    }

    #[test]
    fn names_are_looked_up_without_case_or_extra_spaces() {
        assert_eq!(key("  Fall   ROCK "), "fall rock");
        assert_eq!(key("Fall Rock"), key("fall rock"));
    }

    #[test]
    fn a_place_reads_district_tier_and_colony_and_old_rows_stay_readable() {
        assert_eq!(place(Some(("Fall Rock", 2)), 0, 12), "Fall Rock T2 · colonie 12");
        assert_eq!(place(None, 3, 12), "District 3 · colonie 12");
        assert_eq!(short_place(Some(("Fall Rock", 2)), 0, 12), "Fall Rock T2 C12");
        assert_eq!(short_place(None, 3, 12), "D3 C12");
        assert_eq!(named("Fall Rock", 3).label(), "Fall Rock T3");
    }
}
