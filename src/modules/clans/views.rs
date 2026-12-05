//! Rendu des clans adverses sur Discord (fiche, liste) et détails du journal
//! du staff. Fonctions pures.

use super::{
    Clash, Source, Status, Tally,
    actions::{Detail, Summary},
    service::{Clan, ManualClash, Note},
};
use crate::util::{
    format::{MESSAGE_LIMIT, bounded_lines, plural, truncate},
    time::format_date_label,
};

/// Notes et affrontements montrés par `/clan voir` (le site montre tout).
pub const SHOWN: usize = 5;
/// Extrait d'une note dans le journal.
const EXCERPT: usize = 100;

/// « 2 victoires · 1 défaite · 0 nul ».
pub fn tally_line(tally: Tally) -> String {
    format!(
        "{} victoire{} · {} défaite{} · {} nul{}",
        tally.victories,
        plural(tally.victories as usize),
        tally.defeats,
        plural(tally.defeats as usize),
        tally.draws,
        plural(tally.draws as usize)
    )
}

/// Ligne d'un affrontement : « 🏆 <t:…:d> Raid sur la base de Alpha — Attaquant : [KRA] ».
pub fn clash_line(clash: &Clash) -> String {
    let emoji = clash.result.map_or("❔", |r| r.emoji());
    let origin = match clash.source {
        Source::Manuel(_) => "",
        Source::Alerte(_) => " (alerte raid)",
        Source::Op(_) => " (op)",
    };
    let mut line = format!("{emoji} <t:{}:d> {}{origin}", clash.at.unix(), clash.title);
    if let Some(detail) = &clash.detail {
        line.push_str(&format!(" — {detail}"));
    }
    line
}

/// Fiche d'un clan pour `/clan voir`, tenue dans un message.
pub fn detail_text(detail: &Detail) -> String {
    let clan = &detail.clan;
    let status = clan.status();
    let mut lines = vec![
        format!("{} **{}** — {}", status.emoji(), clan.display(), status.label()),
        format!("Statut depuis <t:{}:D> · bilan : {}", clan.status_changed_at.unix(), tally_line(detail.tally)),
        String::new(),
        "📝 **Notes du staff**".to_owned(),
    ];
    if detail.notes.is_empty() {
        lines.push("Aucune note : un Lieutenant en écrit avec `/clan note`.".to_owned());
    }
    lines.extend(detail.notes.iter().take(SHOWN).map(|note| {
        format!("• <t:{}:d> <@{}> : {}", note.created_at.unix(), note.author_id, truncate(&note.body, 300))
    }));
    if detail.notes.len() > SHOWN {
        lines.push(format!("… et {} autre(s) sur le site.", detail.notes.len() - SHOWN));
    }
    lines.push(String::new());
    lines.push("⚔️ **Derniers affrontements**".to_owned());
    if detail.clashes.is_empty() {
        lines.push("Aucun affrontement connu.".to_owned());
    }
    lines.extend(detail.clashes.iter().take(SHOWN).map(|clash| format!("• {}", clash_line(clash))));
    if detail.clashes.len() > SHOWN {
        lines.push(format!("… et {} autre(s) sur le site.", detail.clashes.len() - SHOWN));
    }
    bounded_lines(&lines, MESSAGE_LIMIT, |hidden| format!("… {hidden} ligne(s) de plus sur le site."))
}

/// Liste des clans pour `/clan liste`, groupée par statut (hostiles d'abord).
pub fn list_text(summaries: &[Summary], only: Option<Status>) -> String {
    let order = [Status::Hostile, Status::Treve, Status::Neutre, Status::Allie];
    let mut lines = Vec::new();
    for status in order.into_iter().filter(|s| only.is_none_or(|only| only == *s)) {
        let clans: Vec<&Summary> = summaries.iter().filter(|s| s.clan.status() == status).collect();
        if clans.is_empty() {
            continue;
        }
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push(format!("{} **{}** ({})", status.emoji(), status.label(), clans.len()));
        lines.extend(clans.iter().map(|s| {
            let mut line = format!("• **{}**", s.clan.display());
            if s.tally.total() > 0 {
                line.push_str(&format!(" — {}", tally_line(s.tally)));
            }
            line
        }));
    }
    if lines.is_empty() {
        return match only {
            Some(status) => format!("Aucun clan au statut {}.", status.label().to_lowercase()),
            None => "Aucun clan dans la liste : un Lieutenant en ajoute avec `/clan ajouter`.".to_owned(),
        };
    }
    bounded_lines(&lines, MESSAGE_LIMIT, |hidden| format!("… {hidden} clan(s) de plus sur le site."))
}

/// Détail du journal : « **[KRA] Les Krakens** · Hostile ».
pub fn journal_clan(clan: &Clan) -> String {
    format!("**{}** · {}", clan.display(), clan.status().label())
}

/// Détail du journal pour une fiche modifiée.
pub fn journal_edit(before: &Clan, after: &Clan) -> String {
    format!("**{}** → **{}**", before.display(), after.display())
}

/// Détail du journal pour un changement de statut.
pub fn journal_status(clan: &Clan, before: Status) -> String {
    format!("**{}** · {} → {}", clan.display(), before.label(), clan.status().label())
}

/// Détail du journal pour une note écrite ou retirée (extrait).
pub fn journal_note(clan: &Clan, note: &Note) -> String {
    format!("**{}** · « {} »", clan.display(), truncate(&note.body, EXCERPT))
}

/// Détail du journal pour un affrontement noté ou retiré.
pub fn journal_clash(clan: &Clan, clash: &ManualClash) -> String {
    let outcome = clash.outcome();
    format!(
        "**{}** · {} {} le {}",
        clan.display(),
        outcome.emoji(),
        outcome.label(),
        format_date_label(clash.occurred_at)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::clans::Outcome;

    #[test]
    fn a_tally_reads_with_plurals() {
        let tally = Tally { victories: 2, defeats: 1, draws: 0 };
        assert_eq!(tally_line(tally), "2 victoires · 1 défaite · 0 nul");
    }

    #[test]
    fn a_clash_line_says_where_it_comes_from() {
        let clash = Clash {
            source: Source::Alerte("a1".into()),
            at: crate::util::time::utc(2026, 12, 2, 20, 0, 0),
            result: Some(Outcome::Victoire),
            title: "Raid sur la base de Alpha".into(),
            detail: Some("Attaquant : [KRA]".into()),
        };
        let line = clash_line(&clash);
        assert!(line.starts_with("🏆 <t:"), "{line}");
        assert!(line.ends_with("Raid sur la base de Alpha (alerte raid) — Attaquant : [KRA]"), "{line}");
    }
}
