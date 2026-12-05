//! Messages d'annonce du cycle : rappels avant le wipe et bilan publié au wipe.

use super::panel::{full_trio, server_label};
use super::service::Cycle;
use super::{JAIL_YEAR_COST, JAIL_YEARS_MAX, Reminder, jail_years};
use crate::{
    discord::components::{container, text_displays},
    modules::equipes::service::{Role, Team},
    util::{
        format::{ListBlock, format_price, pack_blocks, truncate},
        time::DbTime,
    },
};
use twilight_model::channel::message::Component;

/// Budget de texte du bilan, sous la limite de 4000 d'un message V2.
const SUMMARY_BUDGET: usize = 3600;

/// Durée lisible : `2 j 3 h`, `23 h 05 min`, `45 min`.
pub fn duration(span: jiff::SignedDuration) -> String {
    let minutes = span.as_mins().max(0);
    let (days, hours, minutes) = (minutes / (24 * 60), minutes / 60 % 24, minutes % 60);
    match (days, hours) {
        (0, 0) => format!("{minutes} min"),
        (0, _) => format!("{hours} h {minutes:02} min"),
        _ => format!("{days} j {hours} h"),
    }
}

/// Règle de prison rappelée avant le wipe.
pub fn jail_rule() -> String {
    const EXAMPLE: i64 = 3_250_000;
    let cap = JAIL_YEAR_COST * i64::from(JAIL_YEARS_MAX);
    format!(
        "💸 **Convertis ton argent** : au wipe, {} $ = 1 an de prison, {JAIL_YEARS_MAX} ans au plus par serveur de jeu \
         et par jour (au-delà de {} $, le reste ne compte pas). Exemple : {} $ → {} ans.",
        format_price(JAIL_YEAR_COST as f64),
        format_price(cap as f64),
        format_price(EXAMPLE as f64),
        jail_years(EXAMPLE)
    )
}

/// Rappel de wipe, avec le temps réellement restant à `now`.
pub fn reminder(cycle: &Cycle, reminder: Reminder, now: DbTime, role_id: Option<&str>) -> String {
    let wipe = cycle.wipe_at.unix();
    let label = server_label(&cycle.server_id, cycle.server_name.as_deref());
    let icon = match reminder {
        Reminder::Day => "⏰",
        Reminder::Hour => "🚨",
    };
    let ping = role_id.map(|role| format!("<@&{role}> ")).unwrap_or_default();
    format!(
        "{icon} {ping}**Wipe de {label} dans {}** (<t:{wipe}:f>, <t:{wipe}:R>).\n{}",
        duration(cycle.wipe_at.0 - now.0),
        jail_rule()
    )
}

/// Ce que contient le bilan d'un cycle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub cycle: Cycle,
    /// Temps de jeu (secondes) par membre, le plus long d'abord.
    pub playtime: Vec<(String, i64)>,
    pub teams: Vec<Team>,
    pub goals: Vec<(u8, String)>,
    /// Distinctions de fin de cycle, déjà rédigées (`stats::Award::line`).
    pub awards: Vec<String>,
}

fn team_line(team: &Team) -> String {
    let titulaires: Vec<String> =
        team.members.iter().filter(|m| m.role == Role::Titulaire).map(|m| format!("<@{}>", m.user_id)).collect();
    let full = if full_trio(team) { " ✅" } else { "" };
    let names = if titulaires.is_empty() { "aucun titulaire".to_owned() } else { titulaires.join(", ") };
    format!("- **{}**{full} : {names}", truncate(&team.name, 40))
}

/// Bilan publié au wipe (Components V2). Les mentions ne notifient personne.
pub fn summary(summary: &Summary) -> Vec<Component> {
    let cycle = &summary.cycle;
    let (opened, wipe) = (cycle.opened_at.unix(), cycle.wipe_at.unix());
    let total: i64 = summary.playtime.iter().map(|(_, seconds)| seconds).sum();
    let header = format!(
        "## 🏁 Bilan du cycle — {}\nDu <t:{opened}:f> au wipe <t:{wipe}:f> · {}\nTemps de jeu du clan : **{}**",
        server_label(&cycle.server_id, cycle.server_name.as_deref()),
        duration(cycle.wipe_at.0 - cycle.opened_at.0),
        duration(jiff::SignedDuration::from_secs(total))
    );
    let blocks = [
        ListBlock {
            header: "### ⏱️ Temps de jeu".to_owned(),
            lines: summary
                .playtime
                .iter()
                .enumerate()
                .map(|(rank, (user, seconds))| {
                    format!("{}. <@{user}> — {}", rank + 1, duration(jiff::SignedDuration::from_secs(*seconds)))
                })
                .collect(),
            empty: "Aucun temps de jeu enregistré.".to_owned(),
        },
        ListBlock {
            header: format!("### 👥 Équipes ({})", summary.teams.len()),
            lines: summary.teams.iter().map(team_line).collect(),
            empty: "Aucune équipe.".to_owned(),
        },
        ListBlock {
            header: "### 🏅 Distinctions".to_owned(),
            lines: summary.awards.clone(),
            empty: "Aucune distinction ce cycle.".to_owned(),
        },
        ListBlock {
            header: "### 🗓️ Objectifs du cycle".to_owned(),
            lines: summary.goals.iter().map(|(day, text)| format!("J{day} — {}", truncate(text, 100))).collect(),
            empty: "Aucun objectif fixé.".to_owned(),
        },
    ];
    let footer = "-# Cycle archivé, consultable sur le site.";
    let budget = SUMMARY_BUDGET - header.len() - footer.len();
    let mut text = vec![header];
    text.extend(pack_blocks(&blocks, budget));
    text.push(footer.to_owned());
    vec![container(Some(0x2ecc71), text_displays(&text.join("\n")))]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discord::components::{v2_text, v2_usage};
    use crate::modules::cycle::service::WipeSource;
    use crate::modules::equipes::service::Member;
    use crate::util::format::V2_TEXT_LIMIT;

    fn at(day: i8, hour: i8, minute: i8) -> DbTime {
        crate::util::time::utc(2026, 12, day, hour, minute, 0)
    }

    fn cycle() -> Cycle {
        Cycle::sample("EU-0 1810", WipeSource::Computed, at(1, 17, 0), at(8, 17, 0))
    }

    #[test]
    fn durations_read_naturally() {
        let d = jiff::SignedDuration::from_mins;
        assert_eq!(duration(d(45)), "45 min");
        assert_eq!(duration(d(23 * 60 + 5)), "23 h 05 min");
        assert_eq!(duration(d(7 * 24 * 60)), "7 j 0 h");
        assert_eq!(duration(d(-3)), "0 min");
    }

    #[test]
    fn a_reminder_gives_the_real_time_left_and_the_jail_rule() {
        let text = reminder(&cycle(), Reminder::Day, at(7, 17, 1), Some("42"));
        assert!(text.starts_with("⏰ <@&42> **Wipe de EU-0 1810 · Burning Peak dans 23 h 59 min**"), "{text}");
        assert!(text.contains(&format!("<t:{}:R>", at(8, 17, 0).unix())));
        assert!(text.contains("Convertis ton argent"));
        // Milliers séparés par une espace fine insécable.
        assert!(text.contains("500\u{202f}000 $ = 1 an de prison, 40 ans au plus"), "{text}");
        assert!(text.contains("20\u{202f}000\u{202f}000 $"));
        assert!(text.contains("3\u{202f}250\u{202f}000 $ → 6 ans"));

        let text = reminder(&cycle(), Reminder::Hour, at(8, 16, 20), None);
        assert!(text.starts_with("🚨 **Wipe de EU-0 1810 · Burning Peak dans 40 min**"), "{text}");
    }

    fn team(name: &str, titulaires: &[&str]) -> Team {
        Team {
            id: name.to_owned(),
            cycle_id: "c".to_owned(),
            name: name.to_owned(),
            color: None,
            captain_id: titulaires[0].to_owned(),
            voice_channel_id: None,
            thread_id: None,
            members: titulaires
                .iter()
                .map(|user| Member { user_id: (*user).to_owned(), role: Role::Titulaire })
                .collect(),
        }
    }

    #[test]
    fn the_summary_tells_the_story_of_the_cycle() {
        let data = Summary {
            cycle: cycle(),
            playtime: vec![("1".into(), 12 * 3600 + 30 * 60), ("2".into(), 45 * 60)],
            teams: vec![team("Les Rats", &["1", "2", "3"]), team("Duo", &["4", "5"])],
            goals: vec![(1, "Base posée".into())],
            awards: vec!["🛡️ **Rempart** — <@1> (3 défenses)".into()],
        };
        let text = v2_text(&summary(&data));
        assert!(text.contains("Bilan du cycle — EU-0 1810 · Burning Peak"));
        assert!(text.contains("7 j 0 h"));
        assert!(text.contains("Temps de jeu du clan : **13 h 15 min**"));
        assert!(text.contains("1. <@1> — 12 h 30 min\n2. <@2> — 45 min"));
        assert!(text.contains("- **Les Rats** ✅ : <@1>, <@2>, <@3>\n- **Duo** : <@4>, <@5>"));
        assert!(text.contains("J1 — Base posée"));
        assert!(text.contains("### 🏅 Distinctions\n🛡️ **Rempart** — <@1> (3 défenses)"), "{text}");
        assert!(text.contains("archivé"));
    }

    #[test]
    fn an_empty_or_huge_summary_stays_readable_and_bounded() {
        let empty = Summary { cycle: cycle(), playtime: vec![], teams: vec![], goals: vec![], awards: vec![] };
        let text = v2_text(&summary(&empty));
        assert!(text.contains("Aucun temps de jeu enregistré.") && text.contains("Aucune équipe."));

        let huge = Summary {
            cycle: cycle(),
            playtime: (0..300).map(|i| (format!("{}", 100_000_000_000_000_000u64 + i), 3600)).collect(),
            teams: (0..100).map(|i| team(&format!("Équipe {i}"), &["111111111111111111", "2", "3"])).collect(),
            goals: (1..=7).map(|day| (day, "y".repeat(300))).collect(),
            awards: (0..5).map(|_| "z".repeat(200)).collect(),
        };
        let components = summary(&huge);
        assert!(v2_usage(&components).0 <= V2_TEXT_LIMIT);
        let text = v2_text(&components);
        assert!(text.contains("autres"), "les listes trop longues sont résumées");
        assert!(text.contains("### 🗓️ Objectifs du cycle"));
    }
}
