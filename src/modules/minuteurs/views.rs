//! Rendu des minuteurs, sans Discord ni base : tableau du clan (Components
//! V2), menus, liste personnelle, message privé d'échéance, journal.

use super::{Kind, Setting, Unit, duration_label, service::Timer};
use crate::{
    discord::components::{
        self, ButtonExt as _, container, row, select_option, separator, string_select, text_display,
    },
    util::{
        format::{TEXT_DISPLAY_LIMIT, bounded_lines, truncate},
        ids::encode_custom_id,
    },
};
use jiff::SignedDuration;
use twilight_model::channel::message::{Component, component::ButtonStyle};

pub const NAMESPACE: &str = "minuteur";
const PANEL_COLOR: u32 = 0x2f_9e_44;
const DUE_COLOR: u32 = 0xf0_8c_00;

/// `custom_id` d'un composant des minuteurs.
pub fn cid(action: &str, id: &str) -> String {
    encode_custom_id(NAMESPACE, action, id, None)
}

/// « Relancer » d'un message privé : hors serveur, le serveur voyage dans l'identifiant.
pub fn relaunch_cid(timer: &Timer) -> String {
    encode_custom_id(NAMESPACE, "relaunch", &timer.id, Some(&timer.guild_id))
}

/// « 🌿 **Culture** — prêt <t:…:R> (<t:…:t>) » ; terminé : « — terminé <t:…:R> ».
pub fn timer_line(timer: &Timer) -> String {
    let head = format!("{} **{}**", timer.kind().emoji(), timer.name);
    match timer.notified_at {
        None => {
            let due = timer.due_at.unix();
            format!("{head} — prêt <t:{due}:R> (<t:{due}:t>)")
        }
        Some(_) => format!("{head} — terminé <t:{}:R>", timer.due_at.unix()),
    }
}

/// Tableau du clan : minuteurs en cours de tous, puis les boutons.
pub fn panel(timers: &[Timer]) -> Vec<Component> {
    let mut inner = vec![text_display(
        "## ⏱️ Minuteurs du clan\nCulture, labo, congélateur, cargo, coffre, blanchiment : lance un minuteur, le bot \
         t'envoie un message privé quand c'est prêt. Tes améliorations sont mémorisées.",
    )];
    inner.push(separator());
    let lines: Vec<String> = timers.iter().map(|t| format!("{} · <@{}>", timer_line(t), t.user_id)).collect();
    inner.push(text_display(if lines.is_empty() {
        "Aucun minuteur en cours.".to_owned()
    } else {
        bounded_lines(&lines, TEXT_DISPLAY_LIMIT, |n| format!("… et {n} autre(s) : tout est sur le site"))
    }));
    inner.push(separator());
    let button = |action: &str, label: &str, style, emoji: &str| {
        Component::Button(components::button(cid(action, "panel"), label, style).with_emoji(emoji))
    };
    inner.push(row(vec![
        button("start", "Lancer un minuteur", ButtonStyle::Success, "⏱️"),
        button("mine", "Mes minuteurs", ButtonStyle::Secondary, "📋"),
        button("upgrades", "Mes améliorations", ButtonStyle::Secondary, "🔧"),
    ]));
    vec![container(Some(PANEL_COLOR), inner)]
}

/// Choix du type à lancer, avec la durée calculée pour la personne.
pub fn kind_menu(choices: &[(Kind, SignedDuration)]) -> Vec<Component> {
    let options = choices
        .iter()
        .map(|(kind, span)| {
            let mut option = select_option(format!("{} — {}", kind.label(), duration_label(*span)), kind.code());
            option.emoji = Some(components::emoji(kind.emoji()));
            option
        })
        .collect();
    vec![row(vec![Component::SelectMenu(string_select(cid("start-kind", "panel"), "Minuteur à lancer", options))])]
}

/// Liste personnelle, sans Markdown de mise en page.
pub fn my_list(timers: &[Timer], upgrades: &str) -> String {
    let mut lines = vec!["⏱️ **Tes minuteurs**".to_owned()];
    if timers.is_empty() {
        lines.push("Aucun minuteur : lance-en un avec `/minuteur lancer` ou le tableau du clan.".to_owned());
    }
    lines.extend(timers.iter().map(timer_line));
    lines.push(String::new());
    lines.push(format!("🔧 Améliorations : {upgrades} (`/minuteur ameliorations`)"));
    lines.join("\n")
}

/// Menus « Arrêter » (tous) et « Relancer » (terminés) sous la liste personnelle.
pub fn my_menus(timers: &[Timer]) -> Vec<Component> {
    let option = |t: &Timer| {
        let mut option = select_option(truncate(&format!("{} ({})", t.name, t.kind().label()), 100), &t.id);
        option.emoji = Some(components::emoji(t.kind().emoji()));
        option
    };
    let mut rows = Vec::new();
    if !timers.is_empty() {
        let options = timers.iter().take(25).map(option).collect();
        rows.push(row(vec![Component::SelectMenu(string_select(cid("stop", "me"), "Arrêter un minuteur", options))]));
    }
    let finished: Vec<_> = timers.iter().filter(|t| !t.is_running()).take(25).map(option).collect();
    if !finished.is_empty() {
        rows.push(row(vec![Component::SelectMenu(string_select(
            cid("relaunch-menu", "me"),
            "Relancer un minuteur terminé",
            finished,
        ))]));
    }
    rows
}

/// Message privé d'échéance, avec « Relancer ».
pub fn due_message(timer: &Timer, guild_name: Option<&str>) -> Vec<Component> {
    let kind = timer.kind();
    let mut text = format!(
        "## ⏰ {} est prêt\n{} {} · {} · lancé <t:{}:t>",
        timer.name,
        kind.emoji(),
        kind.label(),
        duration_label(timer.duration()),
        timer.started_at.unix()
    );
    if let Some(guild) = guild_name {
        text.push_str(&format!("\nServeur : **{guild}**"));
    }
    let relaunch =
        Component::Button(components::button(relaunch_cid(timer), "Relancer", ButtonStyle::Primary).with_emoji("🔁"));
    vec![container(Some(DUE_COLOR), vec![text_display(truncate(&text, TEXT_DISPLAY_LIMIT)), row(vec![relaunch])])]
}

/// « 40 min » ou « 12 % ».
pub fn value_label(setting: Setting, value: i64) -> String {
    match setting.unit() {
        Unit::Minutes => duration_label(SignedDuration::from_mins(value)),
        Unit::Percent => format!("{value} %"),
    }
}

/// Détail du journal pour un réglage changé.
pub fn journal_setting(setting: Setting, before: i64, after: i64) -> String {
    format!("**{}** : {} → {}", setting.label(), value_label(setting, before), value_label(setting, after))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discord::components::{v2_text, v2_usage};
    use crate::util::format::{V2_COMPONENT_LIMIT, V2_TEXT_LIMIT};
    use crate::util::time::{DbTime, utc};

    fn timer(id: &str, kind: Kind, name: &str, due: DbTime) -> Timer {
        Timer {
            id: id.to_owned(),
            guild_id: "g1".to_owned(),
            user_id: "u1".to_owned(),
            kind: kind.code().to_owned(),
            name: name.to_owned(),
            seconds: 2400,
            custom: false,
            started_at: utc(2026, 12, 5, 20, 0, 0),
            due_at: due,
            notified_at: None,
        }
    }

    fn custom_ids(components: &[Component]) -> Vec<String> {
        let mut found = Vec::new();
        let mut stack: Vec<&Component> = components.iter().collect();
        while let Some(component) = stack.pop() {
            match component {
                Component::Container(c) => stack.extend(c.components.iter()),
                Component::ActionRow(r) => stack.extend(r.components.iter()),
                Component::Button(b) => found.push(b.custom_id.clone().unwrap_or_default()),
                Component::SelectMenu(s) => found.push(s.custom_id.clone()),
                _ => {}
            }
        }
        found.sort();
        found
    }

    #[test]
    fn the_clan_board_lists_running_timers_with_their_owner_and_three_buttons() {
        let due = utc(2026, 12, 5, 20, 40, 0);
        let message = panel(&[timer("t1", Kind::Culture, "Plants", due)]);
        let text = v2_text(&message);
        let at = due.unix();
        assert!(text.contains(&format!("🌿 **Plants** — prêt <t:{at}:R> (<t:{at}:t>) · <@u1>")), "{text}");
        assert_eq!(custom_ids(&message), ["minuteur:mine:panel", "minuteur:start:panel", "minuteur:upgrades:panel"]);
        assert!(v2_text(&panel(&[])).contains("Aucun minuteur en cours"));
    }

    #[test]
    fn a_crowded_board_stays_within_discord_limits() {
        let due = utc(2026, 12, 5, 20, 40, 0);
        let many: Vec<Timer> = (0..300).map(|i| timer(&format!("t{i}"), Kind::Coffre, &"n".repeat(40), due)).collect();
        let message = panel(&many);
        let (length, count) = v2_usage(&message);
        assert!(length <= V2_TEXT_LIMIT && count <= V2_COMPONENT_LIMIT, "{length} {count}");
        assert!(v2_text(&message).contains("tout est sur le site"));
    }

    #[test]
    fn the_due_message_carries_relaunch_with_its_server() {
        let mut done = timer("t1", Kind::Labo, "Labo", utc(2026, 12, 5, 21, 0, 0));
        done.notified_at = Some(utc(2026, 12, 5, 21, 0, 0));
        let message = due_message(&done, Some("Les Rats"));
        let text = v2_text(&message);
        assert!(text.contains("⏰ Labo est prêt") && text.contains("40 min") && text.contains("Les Rats"), "{text}");
        assert_eq!(custom_ids(&message), ["minuteur:relaunch:t1:g1"]);
        assert!(timer_line(&done).contains("terminé"));
    }

    #[test]
    fn personal_menus_stop_any_timer_and_relaunch_finished_ones() {
        let due = utc(2026, 12, 5, 20, 40, 0);
        let running = timer("t1", Kind::Culture, "Plants", due);
        let mut done = timer("t2", Kind::Cargo, "Cargo", due);
        done.notified_at = Some(due);
        assert_eq!(custom_ids(&my_menus(&[running.clone(), done])), ["minuteur:relaunch-menu:me", "minuteur:stop:me"]);
        assert_eq!(custom_ids(&my_menus(std::slice::from_ref(&running))), ["minuteur:stop:me"]);
        assert!(my_menus(&[]).is_empty());
        let list = my_list(&[], "Culture nue · réacteur I · aucun outil");
        assert!(list.contains("/minuteur lancer") && list.contains("Culture nue"), "{list}");
        let menu = kind_menu(&Kind::ALL.map(|k| (k, SignedDuration::from_mins(40))));
        assert_eq!(custom_ids(&menu), ["minuteur:start-kind:panel"]);
    }

    #[test]
    fn the_journal_says_what_changed() {
        assert_eq!(journal_setting(Setting::Culture, 60, 45), "**Culture, sans amélioration** : 1 h → 45 min");
        assert_eq!(journal_setting(Setting::Outil, 20, 25), "**Ouverture : temps gagné par outil** : 20 % → 25 %");
    }
}
