//! Sanctions : le staff avertit un membre du clan, note un fait à son sujet, ou
//! lève une sanction. Rien n'est effacé : une levée garde la trace de qui,
//! quand et pourquoi. L'historique est réservé au staff (`sanction.voir`) et au
//! rôle Modo, rôle à part qui ouvre les sanctions sans passer par les rangs.
//! Aucune exclusion automatique : le bot compte les avertissements actifs, le
//! staff décide.
//!
//! Ce fichier tient les règles pures (saisie, droits, levée, décompte) ; la
//! base, Discord et le site sont dans les sous-modules.

pub mod actions;
pub mod commands;
pub mod service;

pub use service::Sanction;

use crate::modules::permissions::Perm;

/// Motif d'une sanction, motif d'une levée (caractères).
pub const REASON_MAX: usize = 1000;
pub const LIFT_REASON_MAX: usize = 500;

pub const SELF_SANCTION: &str = "Tu ne peux pas te sanctionner toi-même.";
pub const SELF_LIFT: &str = "Tu ne peux pas lever une sanction qui te vise : demande à un autre membre du staff.";
pub const ALREADY_LIFTED: &str = "Cette sanction est déjà levée.";
pub const NO_SANCTION: &str = "Sanction introuvable sur ce serveur.";

/// Nature d'une sanction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Avertissement : le membre en est prévenu (message privé, sauf choix contraire).
    Warning,
    /// Note du staff : jamais montrée au membre.
    Note,
}

impl Kind {
    pub const ALL: [Self; 2] = [Self::Warning, Self::Note];

    pub fn code(self) -> &'static str {
        match self {
            Self::Warning => "avertissement",
            Self::Note => "note",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.code() == code.trim())
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Warning => "Avertissement",
            Self::Note => "Note",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Self::Warning => "⚠️",
            Self::Note => "📝",
        }
    }
}

/// Motif obligatoire : sans espaces autour, `max` caractères au plus.
pub fn clean_reason(raw: &str, max: usize) -> Result<String, String> {
    let reason = raw.trim();
    if reason.is_empty() {
        return Err("Indique le motif.".to_owned());
    }
    if reason.chars().count() > max {
        return Err(format!("Le motif tient en {max} caractères au plus."));
    }
    Ok(reason.to_owned())
}

/// Motif facultatif : vide devient `None`.
pub fn clean_optional(raw: Option<&str>, max: usize) -> Result<Option<String>, String> {
    match raw.map(str::trim).filter(|r| !r.is_empty()) {
        None => Ok(None),
        Some(reason) => clean_reason(reason, max).map(Some),
    }
}

/// Le rôle Modo vaut pour qui fait partie du clan (le rôle membre reste le passage obligé).
pub fn holds_modo(in_group: bool, modo_role: Option<&str>, roles: &[String]) -> bool {
    in_group && modo_role.is_some_and(|modo| roles.iter().any(|r| r == modo))
}

/// Actions que le rôle Modo ouvre.
pub fn opened_by_modo(perm: Perm) -> bool {
    matches!(perm, Perm::SanctionVoir | Perm::SanctionGerer)
}

/// Refus de sanctionner `target` au nom de `author`.
pub fn target_refusal(target: &str, author: &str) -> Option<&'static str> {
    (target == author).then_some(SELF_SANCTION)
}

/// Refus de lever `sanction` au nom de `by`.
pub fn lift_refusal(sanction: &Sanction, by: &str) -> Option<&'static str> {
    if sanction.lifted_at.is_some() {
        Some(ALREADY_LIFTED)
    } else if sanction.user_id == by {
        Some(SELF_LIFT)
    } else {
        None
    }
}

/// Décompte des sanctions d'un membre.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub active_warnings: usize,
    pub notes: usize,
    pub lifted: usize,
}

impl Tally {
    /// Décompte d'une liste (le bot compte en base : `service::tally_of`).
    #[cfg(test)]
    pub fn of(sanctions: &[Sanction]) -> Self {
        let mut tally = Self::default();
        for sanction in sanctions {
            match (sanction.lifted_at.is_some(), sanction.kind()) {
                (true, _) => tally.lifted += 1,
                (false, Kind::Warning) => tally.active_warnings += 1,
                (false, Kind::Note) => tally.notes += 1,
            }
        }
        tally
    }

    /// « 2 avertissements actifs · 1 note · 1 levée ».
    pub fn label(&self) -> String {
        let s = |n: usize| crate::util::format::plural(n);
        let mut parts = Vec::new();
        if self.active_warnings > 0 {
            parts.push(format!(
                "{} avertissement{} actif{}",
                self.active_warnings,
                s(self.active_warnings),
                s(self.active_warnings)
            ));
        }
        if self.notes > 0 {
            parts.push(format!("{} note{}", self.notes, s(self.notes)));
        }
        if self.lifted > 0 {
            parts.push(format!("{} levée{}", self.lifted, s(self.lifted)));
        }
        if parts.is_empty() { "Aucune sanction".to_owned() } else { parts.join(" · ") }
    }
}

/// Message privé d'un avertissement : le serveur et le motif, pas l'auteur.
pub fn warning_message(guild_name: &str, reason: &str) -> String {
    format!(
        "⚠️ Tu as reçu un avertissement du staff sur **{guild_name}**.\n> {}\n\nLes avertissements sont \
         consignés ; aucune exclusion automatique. Une question : ouvre un ticket auprès du staff.",
        reason.replace('\n', "\n> ")
    )
}

/// Motif cité dans le journal du staff (le détail complet reste sur la sanction).
const JOURNAL_REASON_MAX: usize = 200;

/// Ligne du journal pour une sanction donnée.
pub fn journal_created(sanction: &Sanction) -> String {
    let kind = sanction.kind();
    format!(
        "{} {} — **{}** : {}",
        kind.emoji(),
        kind.label(),
        sanction.user_name,
        crate::util::format::truncate(&sanction.reason, JOURNAL_REASON_MAX)
    )
}

/// Ligne du journal pour une levée.
pub fn journal_lifted(sanction: &Sanction) -> String {
    let kind = sanction.kind();
    let head = format!("{} {} — **{}** levée", kind.emoji(), kind.label(), sanction.user_name);
    match &sanction.lift_reason {
        Some(reason) => format!("{head} : {}", crate::util::format::truncate(reason, JOURNAL_REASON_MAX)),
        None => head,
    }
}

/// Lignes de l'historique d'un membre sur Discord, des plus récentes aux plus anciennes.
pub fn history_lines(sanctions: &[Sanction]) -> Vec<String> {
    sanctions
        .iter()
        .map(|s| {
            let kind = s.kind();
            let mut line = format!(
                "{} **{}** · {} · par {}\n> {}",
                kind.emoji(),
                kind.label(),
                crate::util::time::format_date_label(s.created_at),
                s.author_name,
                crate::util::format::truncate(&s.reason, JOURNAL_REASON_MAX).replace('\n', " ")
            );
            if s.lifted_at.is_some() {
                line.push_str(&format!("\n↩️ Levée par {}", s.lifted_by_name.as_deref().unwrap_or("le staff")));
                if let Some(reason) = &s.lift_reason {
                    line.push_str(&format!(" : {}", crate::util::format::truncate(reason, JOURNAL_REASON_MAX)));
                }
            }
            line
        })
        .collect()
}

/// Historique d'un membre, dans la limite d'un message : décompte complet
/// (`tally`, compté en base), puis les sanctions `shown`, les plus récentes.
pub fn history_text(name: &str, tally: Tally, shown: &[Sanction]) -> String {
    let total = tally.active_warnings + tally.notes + tally.lifted;
    let head = if total == 0 {
        format!("**{name}** — Aucune sanction.")
    } else {
        format!("**{name}** — {} · aucune exclusion automatique", tally.label().to_lowercase())
    };
    // Sanctions non lues (au-delà de `shown`) : annoncées avec celles qui ne tiennent pas.
    let unread = total.saturating_sub(shown.len());
    let overflow = |n: usize| {
        let n = n + unread;
        format!("… et {n} plus ancienne{} (tout l'historique sur le site)", crate::util::format::plural(n))
    };
    // Place gardée pour l'annonce des non lues, ajoutée si aucune ligne n'est coupée.
    let reserve = if unread > 0 { overflow(0).len() + 1 } else { 0 };
    let budget = crate::util::format::MESSAGE_LIMIT - head.len() - 2 - reserve;
    let lines = history_lines(shown);
    let mut body = crate::util::format::bounded_lines(&lines, budget, overflow);
    let cut = body != lines.join("\n");
    if unread > 0 && !cut {
        body = if body.is_empty() { overflow(0) } else { format!("{body}\n{}", overflow(0)) };
    }
    if body.is_empty() { head } else { format!("{head}\n\n{body}") }
}

/// Refus d'un rôle Modo : @everyone (`guild` : son identifiant), rôle géré par
/// une intégration, ou rôle d'un rang (il ouvrirait les sanctions à tout le rang).
pub fn modo_role_refusal(
    role: &str,
    guild: &str,
    ranks: &crate::modules::permissions::Roles,
    managed: bool,
) -> Option<String> {
    if role == guild {
        return Some("@everyone ne peut pas être le rôle Modo : choisis un rôle à part.".to_owned());
    }
    if managed {
        return Some("Ce rôle est géré par une intégration : choisis un rôle à part pour les Modos.".to_owned());
    }
    let is_rank = [&ranks.member, &ranks.grade, &ranks.lead].into_iter().any(|r| r.as_deref() == Some(role));
    is_rank.then(|| {
        "Ce rôle est celui d'un rang du clan : il ouvrirait les sanctions à tout le rang. Crée un rôle Modo à part, \
         puis `/config sanctions role_modo:@…`."
            .to_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::time::DbTime;

    #[test]
    fn kinds_keep_their_code() {
        for kind in Kind::ALL {
            assert_eq!(Kind::from_code(kind.code()), Some(kind));
        }
        assert_eq!(Kind::from_code("exclusion"), None);
        assert_eq!(Kind::Warning.label(), "Avertissement");
    }

    #[test]
    fn a_reason_is_trimmed_required_and_bounded() {
        assert_eq!(clean_reason("  Insultes en vocal  ", REASON_MAX), Ok("Insultes en vocal".to_owned()));
        assert!(clean_reason("   ", REASON_MAX).is_err());
        assert!(clean_reason(&"é".repeat(REASON_MAX), REASON_MAX).is_ok(), "compté en caractères");
        assert!(clean_reason(&"é".repeat(REASON_MAX + 1), REASON_MAX).is_err());
        assert_eq!(clean_optional(Some("  "), LIFT_REASON_MAX), Ok(None));
        assert_eq!(clean_optional(Some(" Erreur "), LIFT_REASON_MAX), Ok(Some("Erreur".to_owned())));
        assert!(clean_optional(Some(&"x".repeat(LIFT_REASON_MAX + 1)), LIFT_REASON_MAX).is_err());
    }

    #[test]
    fn the_modo_role_opens_sanctions_to_clan_members_only() {
        let roles = ["7".to_owned(), "9".to_owned()];
        assert!(holds_modo(true, Some("9"), &roles), "Modo du clan");
        assert!(!holds_modo(false, Some("9"), &roles), "Modo hors du clan : rien");
        assert!(!holds_modo(true, Some("8"), &roles), "autre rôle");
        assert!(!holds_modo(true, None, &roles), "aucun rôle Modo réglé");
        let opened: Vec<_> = Perm::ALL.iter().filter(|p| opened_by_modo(**p)).map(|p| p.key()).collect();
        assert_eq!(
            opened,
            ["sanction.voir", "sanction.gerer"],
            "les sanctions seulement (les tickets se règlent dans le module ticket)"
        );
    }

    #[test]
    fn nobody_sanctions_themselves_and_a_sanction_is_lifted_once() {
        assert_eq!(target_refusal("42", "42"), Some(SELF_SANCTION));
        assert_eq!(target_refusal("42", "43"), None);
        let active = Sanction::sample("s1", "42", Kind::Warning);
        assert_eq!(lift_refusal(&active, "43"), None);
        assert_eq!(lift_refusal(&active, "42"), Some(SELF_LIFT));
        let mut lifted = active.clone();
        lifted.lifted_at = Some(DbTime::now());
        assert_eq!(lift_refusal(&lifted, "43"), Some(ALREADY_LIFTED));
    }

    #[test]
    fn the_tally_counts_active_warnings_and_never_excludes() {
        let mut lifted = Sanction::sample("s2", "42", Kind::Warning);
        lifted.lifted_at = Some(DbTime::now());
        let sanctions = [
            Sanction::sample("s1", "42", Kind::Warning),
            lifted,
            Sanction::sample("s3", "42", Kind::Note),
            Sanction::sample("s4", "42", Kind::Warning),
        ];
        let tally = Tally::of(&sanctions);
        assert_eq!(tally, Tally { active_warnings: 2, notes: 1, lifted: 1 });
        assert_eq!(tally.label(), "2 avertissements actifs · 1 note · 1 levée");
        assert_eq!(Tally::default().label(), "Aucune sanction");
    }

    #[test]
    fn the_warning_message_names_the_server_not_the_author() {
        let text = warning_message("Clan", "Insultes en vocal");
        assert!(text.contains("**Clan**") && text.contains("Insultes en vocal"), "{text}");
        assert!(text.contains("aucune exclusion automatique"), "{text}");
    }

    #[test]
    fn the_journal_names_the_member_and_quotes_the_reason() {
        let warning = Sanction::sample("s1", "42", Kind::Warning);
        assert_eq!(journal_created(&warning), "⚠️ Avertissement — **Elodie** : Insultes en vocal");
        let mut lifted = Sanction::sample("s1", "42", Kind::Note);
        lifted.lift_reason = Some("Erreur de personne".to_owned());
        assert_eq!(journal_lifted(&lifted), "📝 Note — **Elodie** levée : Erreur de personne");
        lifted.lift_reason = None;
        assert_eq!(journal_lifted(&lifted), "📝 Note — **Elodie** levée");
        let long = Sanction { reason: "x".repeat(400), ..warning };
        assert!(journal_created(&long).chars().count() < 260, "motif abrégé dans le journal");
    }

    #[test]
    fn the_history_shows_the_tally_then_each_sanction() {
        let mut lifted = Sanction::sample("s1", "42", Kind::Warning);
        lifted.created_at = crate::util::time::utc(2026, 12, 1, 19, 0, 0);
        lifted.lifted_at = Some(DbTime::now());
        lifted.lifted_by_name = Some("Marc".to_owned());
        let lines = history_lines(&[lifted]);
        assert_eq!(
            lines[0],
            "⚠️ **Avertissement** · 01/12/2026 20:00 · par Lina\n> Insultes en vocal\n↩️ Levée par Marc"
        );
        let note = Tally { notes: 1, ..Tally::default() };
        let text = history_text("Elodie", note, &[Sanction::sample("s2", "42", Kind::Note)]);
        assert!(text.starts_with("**Elodie** — 1 note · aucune exclusion automatique"), "{text}");
        assert!(history_text("Elodie", Tally::default(), &[]).contains("Aucune sanction"));
        let many: Vec<_> = (0..40)
            .map(|i| Sanction { reason: "x".repeat(300), ..Sanction::sample(&i.to_string(), "42", Kind::Note) })
            .collect();
        let forty = Tally { notes: 40, ..Tally::default() };
        assert!(history_text("Elodie", forty, &many).len() <= crate::util::format::MESSAGE_LIMIT);
    }

    #[test]
    fn the_history_counts_everything_even_beyond_what_it_shows() {
        // 30 sanctions dont 3 avertissements actifs parmi les plus anciennes : seules 2 sont montrées.
        let tally = Tally { active_warnings: 3, notes: 27, lifted: 0 };
        let shown = [Sanction::sample("s1", "42", Kind::Note), Sanction::sample("s2", "42", Kind::Note)];
        let text = history_text("Elodie", tally, &shown);
        assert!(text.starts_with("**Elodie** — 3 avertissements actifs · 27 notes"), "{text}");
        assert!(text.ends_with("… et 28 plus anciennes (tout l'historique sur le site)"), "{text}");
    }

    #[test]
    fn the_modo_role_is_a_role_apart() {
        use crate::modules::permissions::Roles;
        let ranks = Roles { member: Some("1".into()), grade: Some("2".into()), lead: Some("3".into()) };
        assert_eq!(modo_role_refusal("8", "10", &ranks, false), None);
        assert!(modo_role_refusal("10", "10", &ranks, false).unwrap().contains("@everyone"));
        for rank in ["1", "2", "3"] {
            assert!(modo_role_refusal(rank, "10", &ranks, false).unwrap().contains("rang"), "{rank}");
        }
        assert!(modo_role_refusal("8", "10", &ranks, true).unwrap().contains("géré"));
    }
}
