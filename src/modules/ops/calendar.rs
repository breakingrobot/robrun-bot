//! Export des ops au format iCalendar (RFC 5545), téléchargé depuis le site
//! (cookie de session : pas d'abonnement par lien) puis importé dans un
//! agenda. Une op = un événement, de son début (combat pour un conflit) à sa
//! fin prévue ; une op annulée reste avec le statut « annulé » pour qu'un
//! nouvel import la retire (même `UID`).

use super::{Outcome, phases, service::Op, views};
use crate::util::time::DbTime;
use chrono::Duration;

/// Durée prévue d'une op qui n'est pas un conflit.
const DEFAULT_MINUTES: i64 = 60;

/// Fin prévue : fin du combat pour un conflit, 1 h après le début sinon.
pub fn ends_at(op: &Op) -> DbTime {
    phases(op.kind(), op.starts_at)
        .last()
        .map_or(DbTime(op.starts_at.0 + Duration::minutes(DEFAULT_MINUTES)), |phase| phase.ends)
}

fn stamp(at: DbTime) -> String {
    at.0.format("%Y%m%dT%H%M%SZ").to_string()
}

/// Échappe un texte (`\`, `;`, `,`, retours à la ligne).
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c => out.push(c),
        }
    }
    out
}

/// Plie une ligne à 75 octets (suite précédée d'une espace), sans couper un caractère.
fn fold(line: &str, out: &mut String) {
    let mut width = 0;
    for c in line.chars() {
        let len = c.len_utf8();
        if width + len > 75 {
            out.push_str("\r\n ");
            width = 1;
        }
        out.push(c);
        width += len;
    }
    out.push_str("\r\n");
}

/// Une op à exporter, avec le lien vers son message (ou le site).
pub struct Entry<'a> {
    pub op: &'a Op,
    pub url: Option<String>,
}

/// Calendrier complet. `now` : horodatage de l'export.
pub fn ics(name: &str, entries: &[Entry<'_>], now: DbTime) -> String {
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_owned(),
        "VERSION:2.0".to_owned(),
        "PRODID:-//Bot du groupe//Ops//FR".to_owned(),
        "CALSCALE:GREGORIAN".to_owned(),
        "METHOD:PUBLISH".to_owned(),
        format!("X-WR-CALNAME:{}", escape(name)),
    ];
    for Entry { op, url } in entries {
        lines.push("BEGIN:VEVENT".to_owned());
        lines.push(format!("UID:op-{}@bot-du-groupe", op.id));
        lines.push(format!("DTSTAMP:{}", stamp(now)));
        lines.push(format!("DTSTART:{}", stamp(op.starts_at)));
        lines.push(format!("DTEND:{}", stamp(ends_at(op))));
        lines.push(format!("SUMMARY:{}", escape(&views::op_title(op))));
        let mut description = Vec::new();
        if let Some(size) = views::size_label(op.kind(), op.size) {
            description.push(format!("Effectif : {size}"));
        }
        if let Some(outcome) = op.outcome() {
            description.push(format!("Résultat : {}", outcome.label()));
        }
        if let Some(note) = &op.result_note {
            description.push(note.clone());
        }
        if !description.is_empty() {
            lines.push(format!("DESCRIPTION:{}", escape(&description.join("\n"))));
        }
        if let Some(url) = url {
            lines.push(format!("URL:{url}"));
        }
        let status = if op.outcome() == Some(Outcome::Annulee) { "CANCELLED" } else { "CONFIRMED" };
        lines.push(format!("STATUS:{status}"));
        lines.push("END:VEVENT".to_owned());
    }
    lines.push("END:VCALENDAR".to_owned());
    let mut out = String::new();
    for line in &lines {
        fold(line, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::ops::Kind;
    use chrono::TimeZone as _;

    fn utc(day: u32, hour: u32, minute: u32) -> DbTime {
        DbTime(chrono::Utc.with_ymd_and_hms(2026, 12, day, hour, minute, 0).unwrap())
    }

    #[test]
    fn an_op_ends_with_its_combat_or_an_hour_later() {
        let commerce = Op::sample("a", Kind::Commerce, "Port", Some(3), utc(5, 16, 30));
        assert_eq!(ends_at(&commerce), utc(5, 17, 0));
        let raid = Op::sample("b", Kind::Raid, "Raid", None, utc(5, 21, 0));
        assert_eq!(ends_at(&raid), utc(5, 22, 0));
    }

    #[test]
    fn the_calendar_lists_each_op_as_an_event() {
        let commerce = Op::sample("a", Kind::Commerce, "Port, nord; quai", Some(3), utc(5, 16, 30));
        let mut raid = Op::sample("b", Kind::Raid, "Raid", None, utc(6, 21, 0));
        raid.close_for_test(Outcome::Annulee, None);
        let entries = [
            Entry { op: &commerce, url: Some("https://discord.com/channels/1/2/3".to_owned()) },
            Entry { op: &raid, url: None },
        ];
        let text = ics("Ops du clan", &entries, utc(4, 12, 0));
        assert!(text.starts_with("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n"), "{text}");
        assert!(text.ends_with("END:VCALENDAR\r\n"));
        assert_eq!(text.matches("BEGIN:VEVENT").count(), 2);
        assert!(text.contains("UID:op-a@bot-du-groupe\r\n"));
        assert!(text.contains("DTSTART:20261205T163000Z\r\nDTEND:20261205T170000Z\r\n"));
        assert!(text.contains("SUMMARY:🏪 Conflit de commerce · Port\\, nord\\; quai\r\n"), "{text}");
        assert!(text.contains("DESCRIPTION:Effectif : 3v3\r\n"));
        assert!(text.contains("URL:https://discord.com/channels/1/2/3\r\n"));
        assert!(text.contains("DESCRIPTION:Résultat : Annulée\r\n"));
        assert!(text.contains("STATUS:CONFIRMED") && text.contains("STATUS:CANCELLED"));
    }

    #[test]
    fn long_lines_are_folded_without_cutting_a_character() {
        let mut out = String::new();
        let line = format!("SUMMARY:{}", "é".repeat(60));
        fold(&line, &mut out);
        for part in out.split("\r\n").filter(|p| !p.is_empty()) {
            assert!(part.len() <= 75, "{} octets : {part}", part.len());
        }
        assert_eq!(out.replace("\r\n ", "").trim_end(), line);
    }
}
