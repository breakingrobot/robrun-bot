//! Bons plans : astuces proposées par les membres, validées par le staff,
//! classées par catégorie et par votes, consultables sur Discord et sur le
//! site.
//!
//! Ce fichier tient les règles pures (saisie, catégories, statuts, qui valide,
//! qui vote, qui retire) ; la base, Discord et le site sont dans les
//! sous-modules.

pub mod actions;
pub mod commands;
pub mod config;
pub mod interactions;
pub mod publish;
pub mod service;
pub mod views;

/// Bornes de la saisie.
pub const TITLE_MIN: usize = 3;
pub const TITLE_MAX: usize = 80;
pub const BODY_MIN: usize = 10;
pub const BODY_MAX: usize = 1000;
pub const LINK_MAX: usize = 300;
/// Motif d'un refus, facultatif.
pub const REASON_MAX: usize = 200;
/// Propositions en attente par membre : au-delà, le staff doit d'abord trier.
pub const PENDING_MAX: i64 = 5;
/// Le staff ne valide pas ses propres propositions : un autre regard les relit.
pub const SELF_REVIEW: bool = false;

/// Catégorie d'un bon plan. La liste est fixe : la changer ne demande que ce fichier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Argent,
    Braquage,
    Base,
    Combat,
    Astuce,
}

impl Category {
    pub const ALL: [Self; 5] = [Self::Argent, Self::Braquage, Self::Base, Self::Combat, Self::Astuce];

    pub fn code(self) -> &'static str {
        match self {
            Self::Argent => "argent",
            Self::Braquage => "braquage",
            Self::Base => "base",
            Self::Combat => "combat",
            Self::Astuce => "astuce",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|category| category.code().eq_ignore_ascii_case(code.trim()))
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Argent => "Argent et revente",
            Self::Braquage => "Braquages",
            Self::Base => "Base et construction",
            Self::Combat => "Combat et raids",
            Self::Astuce => "Astuces diverses",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Self::Argent => "💰",
            Self::Braquage => "🏦",
            Self::Base => "🏠",
            Self::Combat => "⚔️",
            Self::Astuce => "💡",
        }
    }
}

/// Statut d'un bon plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Proposé, pas encore relu.
    EnAttente,
    /// Validé par le staff : visible de tout le clan, on peut voter.
    Valide,
    /// Refusé par le staff : seuls l'auteur et le staff le voient.
    Refuse,
    /// Validé puis retiré par le staff (périmé, faux).
    Retire,
}

impl Status {
    pub const ALL: [Self; 4] = [Self::EnAttente, Self::Valide, Self::Refuse, Self::Retire];

    pub fn code(self) -> &'static str {
        match self {
            Self::EnAttente => "EN_ATTENTE",
            Self::Valide => "VALIDE",
            Self::Refuse => "REFUSE",
            Self::Retire => "RETIRE",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.code() == code)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::EnAttente => "En attente",
            Self::Valide => "Validé",
            Self::Refuse => "Refusé",
            Self::Retire => "Retiré",
        }
    }
}

/// Saisie vérifiée d'un bon plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub title: String,
    pub body: String,
    pub category: Category,
    /// Lien vers une illustration ou une source (https).
    pub link: Option<String>,
}

/// Vérifie une proposition.
pub fn parse_draft(title: &str, body: &str, category: &str, link: Option<&str>) -> Result<Draft, String> {
    let title = title.trim();
    let count = title.chars().count();
    if !(TITLE_MIN..=TITLE_MAX).contains(&count) {
        return Err(format!("Le titre tient en {TITLE_MIN} à {TITLE_MAX} caractères."));
    }
    let body = body.trim();
    let count = body.chars().count();
    if !(BODY_MIN..=BODY_MAX).contains(&count) {
        return Err(format!("Le texte tient en {BODY_MIN} à {BODY_MAX} caractères : décris le bon plan."));
    }
    let Some(category) = Category::from_code(category) else {
        let codes: Vec<&str> = Category::ALL.iter().map(|c| c.code()).collect();
        return Err(format!("Catégorie inconnue : choisis parmi {}.", codes.join(", ")));
    };
    let link = match link.map(str::trim).filter(|l| !l.is_empty()) {
        None => None,
        Some(link) => Some(parse_link(link)?),
    };
    Ok(Draft { title: title.to_owned(), body: body.to_owned(), category, link })
}

/// Un lien https, sans espace, de taille raisonnable.
fn parse_link(link: &str) -> Result<String, String> {
    let host = link.strip_prefix("https://").unwrap_or_default();
    if host.is_empty() || host.starts_with('/') || link.chars().any(char::is_whitespace) {
        return Err("Le lien commence par https:// (capture, vidéo, page d'un site).".to_owned());
    }
    if link.chars().count() > LINK_MAX {
        return Err(format!("Le lien tient en {LINK_MAX} caractères."));
    }
    Ok(link.to_owned())
}

/// Motif de refus, facultatif.
pub fn parse_reason(reason: Option<&str>) -> Result<Option<String>, String> {
    match reason.map(str::trim).filter(|r| !r.is_empty()) {
        None => Ok(None),
        Some(reason) if reason.chars().count() > REASON_MAX => {
            Err(format!("Le motif tient en {REASON_MAX} caractères."))
        }
        Some(reason) => Ok(Some(reason.to_owned())),
    }
}

/// Encore une proposition possible pour qui en a déjà `pending` en attente.
pub fn may_propose(pending: i64) -> Result<(), String> {
    if pending >= PENDING_MAX {
        return Err(format!(
            "Tu as déjà {pending} bons plans en attente : le staff doit d'abord les relire (ou retire-en un)."
        ));
    }
    Ok(())
}

/// Validation ou refus : seulement une proposition en attente, et pas la sienne.
pub fn may_review(reviewer: &str, author: &str, status: Status) -> Result<(), String> {
    if status != Status::EnAttente {
        return Err(format!("Ce bon plan n'est plus en attente ({}).", status.label().to_lowercase()));
    }
    if !SELF_REVIEW && reviewer == author {
        return Err("Tu ne valides pas tes propres bons plans : un autre membre du staff s'en charge.".to_owned());
    }
    Ok(())
}

/// Vote « utile » : sur un bon plan validé, pas le sien.
pub fn may_vote(user: &str, author: &str, status: Status) -> Result<(), String> {
    if status != Status::Valide {
        return Err("On ne vote que pour un bon plan validé.".to_owned());
    }
    if user == author {
        return Err("Tu ne votes pas pour ton propre bon plan.".to_owned());
    }
    Ok(())
}

/// Ce que donne « Retirer ».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Withdrawal {
    /// L'auteur retire sa proposition encore en attente : elle disparaît.
    Delete,
    /// Le staff retire un bon plan validé : il reste, marqué retiré.
    Retire,
}

/// L'auteur retire sa proposition en attente ; le staff retire un bon plan validé.
pub fn may_withdraw(user: &str, author: &str, status: Status, manager: bool) -> Result<Withdrawal, String> {
    match status {
        Status::EnAttente if user == author => Ok(Withdrawal::Delete),
        Status::EnAttente => Err("Seul l'auteur retire une proposition en attente ; le staff la refuse.".to_owned()),
        Status::Valide if manager => Ok(Withdrawal::Retire),
        Status::Valide => Err("Seul le staff retire un bon plan validé.".to_owned()),
        Status::Refuse | Status::Retire => Err("Ce bon plan n'est déjà plus en ligne.".to_owned()),
    }
}

/// Qui voit un bon plan : validé, tout le clan ; sinon l'auteur et le staff.
pub fn may_see(user: &str, author: &str, status: Status, manager: bool) -> bool {
    status == Status::Valide || manager || user == author
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tip_has_a_title_a_text_a_category_and_maybe_a_link() {
        let draft = parse_draft("  Revente au port ", "Le port rachète 20 % plus cher.", "ARGENT", Some(" ")).unwrap();
        assert_eq!(draft.title, "Revente au port");
        assert_eq!((draft.category, draft.link), (Category::Argent, None));
        let linked =
            parse_draft("Revente", "Le port rachète plus cher.", "argent", Some("https://x.io/a.png")).unwrap();
        assert_eq!(linked.link.as_deref(), Some("https://x.io/a.png"));
        assert!(parse_draft("ab", "Le port rachète plus cher.", "argent", None).is_err());
        assert!(parse_draft(&"t".repeat(81), "Le port rachète plus cher.", "argent", None).is_err());
        assert!(parse_draft("Revente", "Trop court", "argent", None).is_ok(), "dix caractères suffisent");
        assert!(parse_draft("Revente", "Court", "argent", None).is_err());
        assert!(parse_draft("Revente", &"x".repeat(1001), "argent", None).is_err());
        let unknown = parse_draft("Revente", "Le port rachète plus cher.", "cuisine", None).unwrap_err();
        assert!(unknown.contains("argent, braquage"), "{unknown}");
    }

    #[test]
    fn only_https_links_are_kept() {
        for wrong in ["http://x.io", "javascript:alert(1)", "https://", "https:///x", "https://x.io/a b"] {
            assert!(parse_draft("Revente", "Le port rachète plus cher.", "argent", Some(wrong)).is_err(), "{wrong}");
        }
        let long = format!("https://x.io/{}", "a".repeat(300));
        assert!(parse_draft("Revente", "Le port rachète plus cher.", "argent", Some(&long)).is_err());
    }

    #[test]
    fn categories_and_statuses_round_trip_through_their_code() {
        for category in Category::ALL {
            assert_eq!(Category::from_code(category.code()), Some(category));
        }
        for status in Status::ALL {
            assert_eq!(Status::from_code(status.code()), Some(status));
        }
        assert_eq!(Status::from_code("valide"), None, "le code en base est exact");
    }

    #[test]
    fn a_member_keeps_five_proposals_waiting_at_most() {
        assert_eq!(may_propose(4), Ok(()));
        assert!(may_propose(5).unwrap_err().contains("5 bons plans en attente"));
    }

    #[test]
    fn the_staff_reviews_proposals_of_others_while_they_wait() {
        assert_eq!(may_review("lina", "elodie", Status::EnAttente), Ok(()));
        assert!(may_review("lina", "lina", Status::EnAttente).is_err(), "pas ses propres bons plans");
        assert!(may_review("lina", "elodie", Status::Valide).unwrap_err().contains("validé"));
        assert_eq!(parse_reason(Some("  ")), Ok(None));
        assert_eq!(parse_reason(Some(" Déjà connu ")), Ok(Some("Déjà connu".to_owned())));
        assert!(parse_reason(Some(&"x".repeat(201))).is_err());
    }

    #[test]
    fn members_vote_for_validated_tips_of_others() {
        assert_eq!(may_vote("bruno", "elodie", Status::Valide), Ok(()));
        assert!(may_vote("elodie", "elodie", Status::Valide).is_err());
        assert!(may_vote("bruno", "elodie", Status::EnAttente).is_err());
        assert!(may_vote("bruno", "elodie", Status::Retire).is_err());
    }

    #[test]
    fn the_author_withdraws_a_waiting_proposal_and_the_staff_a_validated_tip() {
        assert_eq!(may_withdraw("elodie", "elodie", Status::EnAttente, false), Ok(Withdrawal::Delete));
        assert!(may_withdraw("lina", "elodie", Status::EnAttente, true).is_err(), "le staff refuse, il ne retire pas");
        assert_eq!(may_withdraw("lina", "elodie", Status::Valide, true), Ok(Withdrawal::Retire));
        assert!(may_withdraw("elodie", "elodie", Status::Valide, false).is_err());
        assert!(may_withdraw("lina", "elodie", Status::Refuse, true).is_err());
    }

    #[test]
    fn a_tip_not_yet_validated_stays_between_its_author_and_the_staff() {
        assert!(may_see("bruno", "elodie", Status::Valide, false));
        assert!(!may_see("bruno", "elodie", Status::EnAttente, false));
        assert!(!may_see("bruno", "elodie", Status::Refuse, false));
        assert!(may_see("elodie", "elodie", Status::Refuse, false));
        assert!(may_see("lina", "elodie", Status::EnAttente, true));
    }
}
