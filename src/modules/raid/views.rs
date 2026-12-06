//! Rendu de l'alerte raid, sans Discord ni base : message de chaque alerte et
//! panneau (Components V2), messages privés, appel au rôle, journal.

use super::{
    Spot, districts,
    service::{Alert, Base},
};
use crate::{
    discord::components::{
        self, ButtonExt as _, container, row, select_option, separator, string_select, text_display,
    },
    util::{
        format::{TEXT_DISPLAY_LIMIT, bounded_lines, truncate},
        ids::encode_custom_id,
    },
};
use twilight_model::channel::message::{Component, component::ButtonStyle};

pub const NAMESPACE: &str = "raid";
const ALERT_COLOR: u32 = 0xe0_31_31;
const CLOSED_COLOR: u32 = 0x86_8e_96;
const PANEL_COLOR: u32 = 0xc9_2a_2a;

/// `custom_id` d'un composant de l'alerte raid.
pub fn cid(action: &str, id: &str) -> String {
    encode_custom_id(NAMESPACE, action, id, None)
}

/// « Raid sur la base « Alpha » ».
pub fn alert_title(alert: &Alert) -> String {
    format!("Raid sur la base « {} »", alert.team_name)
}

/// Une alerte avec ses défenseurs.
pub struct AlertCard<'a> {
    pub alert: &'a Alert,
    pub responders: &'a [String],
}

/// Message d'une alerte : base, qui a lancé, qui est prévenu, qui arrive, boutons.
pub fn alert_message(card: &AlertCard<'_>) -> Vec<Component> {
    let alert = card.alert;
    let raised = alert.raised_at.unix();
    let icon = if alert.is_open() { "🚨" } else { "🏁" };
    let mut head = format!(
        "## {icon} {}\n📍 {}\nLancée par <@{}> <t:{raised}:R> (<t:{raised}:t>)",
        alert_title(alert),
        alert.base_label,
        alert.raised_by
    );
    if alert.is_open() {
        match alert.warned_count {
            0 => {}
            1 => head.push_str("\n📨 1 défenseur en jeu prévenu"),
            n => head.push_str(&format!("\n📨 {n} défenseurs en jeu prévenus")),
        }
        if let Some(called) = alert.escalated_at {
            head.push_str(&format!("\n📣 Rôle Défense appelé <t:{}:R>", called.unix()));
        }
        if let Some(voice) = &alert.voice_channel_id {
            head.push_str(&format!("\n🔊 Vocal de défense : <#{voice}>"));
        }
    }
    if let Some(line) = outcome_line(alert) {
        head.push_str(&format!("\n\n**{line}**"));
    }
    let defenders = if card.responders.is_empty() {
        "Personne n'a encore répondu.".to_owned()
    } else {
        let mentions: Vec<String> = card.responders.iter().map(|user| format!("<@{user}>")).collect();
        format!("**🛡️ J'arrive ({})** : {}", card.responders.len(), mentions.join(", "))
    };
    let color = if alert.is_open() { ALERT_COLOR } else { CLOSED_COLOR };
    let mut inner = vec![
        text_display(truncate(&head, TEXT_DISPLAY_LIMIT)),
        separator(),
        text_display(truncate(&defenders, TEXT_DISPLAY_LIMIT)),
    ];
    if alert.is_open() {
        inner.push(row(vec![
            Component::Button(
                components::button(cid("respond", &alert.id), "J'arrive", ButtonStyle::Danger).with_emoji("🛡️"),
            ),
            Component::Button(
                components::button(cid("close", &alert.id), "Clore", ButtonStyle::Secondary).with_emoji("🏁"),
            ),
        ]));
    }
    vec![container(Some(color), inner)]
}

/// Message privé aux premiers prévenus.
pub fn first_wave_dm(alert: &Alert, link: Option<&str>) -> String {
    let mut text = format!(
        "🚨 **{}** ({}) ! Tu es en jeu et dans la Défense : réponds « J'arrive » sur l'alerte.",
        alert_title(alert),
        alert.base_label
    );
    if let Some(link) = link {
        text.push_str(&format!("\n{link}"));
    }
    text
}

/// Mention des premiers prévenus dans le salon d'alerte.
pub fn first_wave_call(alert: &Alert, users: &[String]) -> String {
    let mentions: Vec<String> = users.iter().map(|user| format!("<@{user}>")).collect();
    format!("🚨 {} **{}** : vous êtes en jeu, « J'arrive » sur l'alerte.", mentions.join(" "), alert_title(alert))
}

/// Appel à tout le rôle Défense (ou, sans rôle réglé, au rôle membre).
pub fn escalation_call(alert: &Alert, role: &str, link: Option<&str>) -> String {
    let mut text = format!(
        "📣 <@&{role}> **{}** ({}) : personne n'a encore répondu. Clique « J'arrive » sur l'alerte.",
        alert_title(alert),
        alert.base_label
    );
    if let Some(link) = link {
        text.push_str(&format!("\n{link}"));
    }
    text
}

/// Une alerte ouverte sur le panneau.
pub struct Listed<'a> {
    pub alert: &'a Alert,
    pub responders: usize,
    pub link: Option<String>,
}

/// Panneau du salon d'alerte : alertes en cours, bases du cycle, boutons.
pub fn panel(bases: &[Base], open: &[Listed<'_>]) -> Vec<Component> {
    let mut inner = vec![text_display(
        "## 🚨 Alerte raid\nBase attaquée ? « Alerte raid » prévient les défenseurs en jeu, puis tout le rôle Défense \
         au bout d'une minute sans réponse. « Rôle Défense » : être prévenu ou non.",
    )];
    inner.push(separator());
    let alerts: Vec<String> = open
        .iter()
        .map(|entry| {
            let title = format!("🚨 {}", alert_title(entry.alert));
            let title = match &entry.link {
                Some(link) => format!("[{title}]({link})"),
                None => title,
            };
            format!("{title} — <t:{}:R> · {} arrive(nt)", entry.alert.raised_at.unix(), entry.responders)
        })
        .collect();
    inner.push(text_display(if alerts.is_empty() {
        "Aucune alerte en cours.".to_owned()
    } else {
        bounded_lines(&alerts, TEXT_DISPLAY_LIMIT / 2, |n| format!("… et {n} autre(s)"))
    }));
    let lines: Vec<String> =
        bases.iter().map(|base| format!("**{}** — {}", base.team_name, base.spot().label())).collect();
    inner.push(text_display(if lines.is_empty() {
        "Aucune base déclarée : les titulaires d'une équipe la déclarent avec « Base de mon équipe ».".to_owned()
    } else {
        format!(
            "**Bases du cycle**\n{}",
            bounded_lines(&lines, TEXT_DISPLAY_LIMIT / 2, |n| format!("… et {n} autre(s)"))
        )
    }));
    inner.push(separator());
    let button = |action: &str, label: &str, style, emoji: &str| {
        Component::Button(components::button(cid(action, "panel"), label, style).with_emoji(emoji))
    };
    inner.push(row(vec![
        button("alert", "Alerte raid", ButtonStyle::Danger, "🚨"),
        button("base", "Base de mon équipe", ButtonStyle::Secondary, "🏠"),
        button("defense", "Rôle Défense", ButtonStyle::Secondary, "🛡️"),
    ]));
    vec![container(Some(PANEL_COLOR), inner)]
}

/// Choix de la base attaquée (plusieurs bases possibles).
pub fn base_menu(bases: &[Base]) -> Vec<Component> {
    let options = bases
        .iter()
        .take(25)
        .map(|base| select_option(truncate(&format!("{} — {}", base.team_name, base.spot().label()), 100), &base.id))
        .collect();
    vec![row(vec![Component::SelectMenu(string_select(cid("alert-base", "panel"), "Base attaquée", options))])]
}

/// Ligne d'historique : « Raid sur la base « Alpha » — <t:…:f> · 🛡️ Repoussé ».
pub fn history_line(alert: &Alert) -> String {
    let mut line = format!("{} — <t:{}:f>", alert_title(alert), alert.raised_at.unix());
    if let Some(outcome) = outcome_line(alert) {
        line.push_str(&format!(" · {outcome}"));
    }
    line
}

/// Refus de retirer un district encore utilisé.
pub fn district_in_use(listed: &districts::service::Listed) -> String {
    format!(
        "{} sert encore ({} base(s), {} cible(s)) : corrige plutôt son nom ; celui d'un autre district les fusionne.",
        listed.district.label(),
        listed.bases,
        listed.cibles
    )
}

/// Correction qui ne change rien (ni journal ni renommage).
pub fn district_unchanged(district: &districts::Named) -> String {
    format!("Rien à changer : **{}** est déjà ainsi.", district.label())
}

/// Journal d'une correction : « Fall Rok T3 → Fall Rock T2 (fusion) ».
pub fn journal_district(corrected: &districts::service::Corrected, before: &str) -> String {
    match corrected {
        districts::service::Corrected::Updated(district) => format!("{before} → **{}**", district.label()),
        districts::service::Corrected::Merged { into, .. } => {
            format!("{before} → **{}** (fusion : bases et cibles y passent)", into.label())
        }
        districts::service::Corrected::Unchanged(_) | districts::service::Corrected::NotFound => before.to_owned(),
    }
}

/// Détail du journal pour une base déclarée ou corrigée.
pub fn journal_base(team: &str, spot: &Spot) -> String {
    format!("**{team}** · {}", spot.label())
}

/// Détail du journal pour une alerte lancée.
pub fn journal_raised(alert: &Alert) -> String {
    format!("**{}** · {}", alert_title(alert), alert.base_label)
}

/// Détail du journal pour une alerte close.
pub fn journal_closed(alert: &Alert) -> String {
    let mut details = format!("**{}**", alert_title(alert));
    if let Some(line) = outcome_line(alert) {
        details.push_str(&format!(" · {line}"));
    }
    details
}

/// Ligne d'issue : « 🛡️ Repoussé — attaquant : [TAG] » ou « ⌛ Close d'office ».
fn outcome_line(alert: &Alert) -> Option<String> {
    alert.closed_at?;
    let mut line = match alert.outcome() {
        Some(outcome) => format!("{} {}", outcome.emoji(), outcome.label()),
        None => "⌛ Close d'office (2 h sans clôture)".to_owned(),
    };
    if let Some(attacker) = &alert.attacker {
        line.push_str(&format!(" — attaquant : {attacker}"));
    }
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discord::components::{v2_text, v2_usage};
    use crate::modules::raid::Outcome;
    use crate::util::format::{V2_COMPONENT_LIMIT, V2_TEXT_LIMIT};
    use crate::util::time::DbTime;

    fn at(hour: i8, minute: i8) -> DbTime {
        crate::util::time::utc(2026, 12, 5, hour, minute, 0)
    }

    fn buttons(components: &[Component]) -> Vec<String> {
        let mut found = Vec::new();
        let mut stack: Vec<&Component> = components.iter().collect();
        while let Some(component) = stack.pop() {
            match component {
                Component::Container(c) => stack.extend(c.components.iter()),
                Component::ActionRow(r) => stack.extend(r.components.iter()),
                Component::Button(b) => found.push(b.label.clone().unwrap_or_default()),
                _ => {}
            }
        }
        found.sort();
        found
    }

    #[test]
    fn an_open_alert_shows_the_base_who_is_warned_and_who_comes() {
        let mut alert = Alert::sample("a1", at(20, 0));
        alert.warned_count = 2;
        alert.voice_channel_id = Some("555".to_owned());
        let responders = ["u5".to_owned(), "u4".to_owned()];
        let message = alert_message(&AlertCard { alert: &alert, responders: &responders });
        let text = v2_text(&message);
        assert!(text.contains("Raid sur la base « Alpha »"), "{text}");
        assert!(text.contains("Fall Rock T2 · colonie 12"), "{text}");
        assert!(text.contains(&format!("<@u1> <t:{}:R>", at(20, 0).unix())), "{text}");
        assert!(text.contains("2 défenseurs en jeu prévenus"), "{text}");
        assert!(text.contains("<#555>"), "{text}");
        assert!(text.contains("J'arrive (2)** : <@u5>, <@u4>"), "{text}");
        assert_eq!(buttons(&message), ["Clore", "J'arrive"]);
        let (length, count) = v2_usage(&message);
        assert!(count <= V2_COMPONENT_LIMIT && length <= V2_TEXT_LIMIT);
    }

    #[test]
    fn a_called_alert_says_so_and_a_closed_one_gives_its_outcome_without_buttons() {
        let mut alert = Alert::sample("a1", at(20, 0));
        alert.escalated_at = Some(at(20, 1));
        let text = v2_text(&alert_message(&AlertCard { alert: &alert, responders: &[] }));
        assert!(text.contains("Rôle Défense appelé"), "{text}");
        assert!(text.contains("Personne n'a encore répondu"), "{text}");

        alert.close_for_test(Some(Outcome::Raidee), Some("[TAG] Rivaux"), at(20, 30));
        let message = alert_message(&AlertCard { alert: &alert, responders: &[] });
        let text = v2_text(&message);
        assert!(text.contains("💥 Base raidée") && text.contains("[TAG] Rivaux"), "{text}");
        assert!(buttons(&message).is_empty());
        alert.close_for_test(None, None, at(22, 0));
        assert!(v2_text(&alert_message(&AlertCard { alert: &alert, responders: &[] })).contains("Close d'office"));
    }

    #[test]
    fn calls_mention_only_who_they_must() {
        let alert = Alert::sample("a1", at(20, 0));
        let dm = first_wave_dm(&alert, Some("https://discord.com/channels/1/2/3"));
        assert!(dm.contains("Raid sur la base « Alpha »") && dm.ends_with("/1/2/3"), "{dm}");
        let call = first_wave_call(&alert, &["u2".to_owned(), "u3".to_owned()]);
        assert!(call.starts_with("🚨 <@u2> <@u3>"), "{call}");
        let escalation = escalation_call(&alert, "77", None);
        assert!(
            escalation.starts_with("📣 <@&77>") && escalation.contains("personne n'a encore répondu"),
            "{escalation}"
        );
    }

    #[test]
    fn the_panel_lists_open_alerts_and_bases_with_its_three_buttons() {
        let base = Base {
            id: "b1".to_owned(),
            team_id: "t1".to_owned(),
            team_name: "Alpha".to_owned(),
            cycle_id: "c1".to_owned(),
            district: 0,
            colony: 12,
            district_id: Some("d1".to_owned()),
            district_name: Some("Fall Rock".to_owned()),
            district_tier: Some(2),
            updated_by: "u1".to_owned(),
            updated_at: at(10, 0),
        };
        let alert = Alert::sample("a1", at(20, 0));
        let listed = [Listed { alert: &alert, responders: 1, link: Some("https://x/1".to_owned()) }];
        let message = panel(std::slice::from_ref(&base), &listed);
        let text = v2_text(&message);
        assert!(text.contains("[🚨 Raid sur la base « Alpha »](https://x/1)") && text.contains("1 arrive"), "{text}");
        assert!(text.contains("**Alpha** — Fall Rock T2 · colonie 12"), "{text}");
        assert_eq!(buttons(&message), ["Alerte raid", "Base de mon équipe", "Rôle Défense"]);
        let empty = v2_text(&panel(&[], &[]));
        assert!(empty.contains("Aucune alerte en cours") && empty.contains("Aucune base déclarée"), "{empty}");
        assert_eq!(base_menu(std::slice::from_ref(&base)).len(), 1);
    }

    #[test]
    fn journal_entries_name_the_team_and_the_outcome() {
        let mut alert = Alert::sample("a1", at(20, 0));
        assert!(journal_raised(&alert).contains("Alpha"));
        alert.close_for_test(Some(Outcome::Repousse), Some("Rivaux"), at(20, 30));
        assert_eq!(journal_closed(&alert), "**Raid sur la base « Alpha »** · 🛡️ Repoussé — attaquant : Rivaux");
        let at_20 = at(20, 0).unix();
        assert_eq!(
            history_line(&alert),
            format!("Raid sur la base « Alpha » — <t:{at_20}:f> · 🛡️ Repoussé — attaquant : Rivaux")
        );
        let rock = districts::Named { id: "d1".to_owned(), name: "Fall Rock".to_owned(), tier: 2 };
        let typo = districts::Named { id: "d2".to_owned(), name: "Fall Rok".to_owned(), tier: 3 };
        let merged = districts::service::Corrected::Merged { from: typo, into: rock.clone() };
        assert_eq!(
            journal_district(&merged, "Fall Rok T3"),
            "Fall Rok T3 → **Fall Rock T2** (fusion : bases et cibles y passent)"
        );
        let listed = districts::service::Listed { district: rock, bases: 1, cibles: 2, created_by: "u1".to_owned() };
        assert!(district_in_use(&listed).starts_with("Fall Rock T2 sert encore (1 base(s), 2 cible(s))"));
        let spot = Spot { district: None, legacy_district: 1, colony: 2 };
        assert_eq!(journal_base("Alpha", &spot), "**Alpha** · District 1 · colonie 2");
    }
}
