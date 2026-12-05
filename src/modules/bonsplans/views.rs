//! Rendu des bons plans, sans Discord ni base : panneau (Components V2),
//! fiche d'un bon plan et ses boutons, listes, journal.

use super::{Category, Status, Withdrawal, may_review, may_vote, may_withdraw, service::Plan};
use crate::{
    discord::components::{
        self, ButtonExt as _, container, row, select_option, separator, string_select, text_display,
    },
    util::{
        format::{MESSAGE_LIMIT, TEXT_DISPLAY_LIMIT, bounded_lines, truncate},
        ids::encode_custom_id,
    },
};
use twilight_model::channel::message::{Component, component::ButtonStyle};

pub const NAMESPACE: &str = "bonplan";
const PANEL_COLOR: u32 = 0xf2_b1_34;
/// Bons plans montrés sur le panneau.
pub const PANEL_TOP: i64 = 5;
/// Bons plans montrés par une liste éphémère (une ligne de menu en tient 25).
pub const LIST_LIMIT: i64 = 25;

/// `custom_id` d'un composant des bons plans.
pub fn cid(action: &str, id: &str) -> String {
    encode_custom_id(NAMESPACE, action, id, None)
}

/// « 💰 **Revente au port** · 👍 3 ».
pub fn plan_line(plan: &Plan) -> String {
    let mut line = format!("{} **{}**", plan.category().emoji(), plan.title);
    if plan.status() == Status::Valide {
        line.push_str(&format!(" · 👍 {}", plan.votes));
    } else {
        line.push_str(&format!(" · {}", plan.status().label()));
    }
    line
}

/// Panneau du salon : meilleurs bons plans, propositions en attente, boutons.
pub fn panel(top: &[Plan], waiting: i64) -> Vec<Component> {
    let mut inner = vec![text_display(
        "## 💡 Bons plans\nLes astuces du clan, relues par le staff. « Proposer » envoie la tienne en relecture ; \
         « Parcourir » les montre par catégorie, avec le vote 👍 pour les plus utiles.",
    )];
    inner.push(separator());
    let lines: Vec<String> = top.iter().map(plan_line).collect();
    inner.push(text_display(if lines.is_empty() {
        "Aucun bon plan validé pour l'instant : propose le premier.".to_owned()
    } else {
        format!(
            "**Les plus utiles**\n{}",
            bounded_lines(&lines, TEXT_DISPLAY_LIMIT / 2, |n| format!("… et {n} autre(s)"))
        )
    }));
    if waiting > 0 {
        inner.push(text_display(format!("📝 {waiting} proposition(s) en attente de relecture.")));
    }
    inner.push(separator());
    let button = |action: &str, label: &str, style, emoji: &str| {
        Component::Button(components::button(cid(action, "panel"), label, style).with_emoji(emoji))
    };
    inner.push(row(vec![
        button("propose", "Proposer", ButtonStyle::Primary, "✍️"),
        button("browse", "Parcourir", ButtonStyle::Secondary, "📚"),
        button("review", "À relire", ButtonStyle::Secondary, "🧐"),
    ]));
    vec![container(Some(PANEL_COLOR), inner)]
}

/// Ce que la personne qui regarde un bon plan peut en faire.
#[derive(Clone, Copy, Debug)]
pub struct Viewer<'a> {
    pub me: &'a str,
    pub manager: bool,
    pub voted: bool,
}

/// Fiche d'un bon plan (texte d'un message éphémère).
pub fn plan_text(plan: &Plan) -> String {
    let category = plan.category();
    let mut text = format!("## {} {}\n{}\n", category.emoji(), plan.title, plan.body);
    if let Some(link) = &plan.link {
        text.push_str(&format!("🔗 {link}\n"));
    }
    text.push_str(&format!(
        "\n-# {} · proposé par <@{}> <t:{}:R>",
        category.label(),
        plan.author,
        plan.created_at.unix()
    ));
    match plan.status() {
        Status::Valide => text.push_str(&format!(" · 👍 {}", plan.votes)),
        status => {
            text.push_str(&format!(" · **{}**", status.label()));
            if let Some(note) = &plan.review_note {
                text.push_str(&format!(" : {note}"));
            }
        }
    }
    truncate(&text, MESSAGE_LIMIT)
}

/// Boutons d'une fiche, selon ce que la personne peut faire.
pub fn plan_buttons(plan: &Plan, viewer: Viewer<'_>) -> Vec<Component> {
    let status = plan.status();
    let mut buttons = Vec::new();
    if may_vote(viewer.me, &plan.author, status).is_ok() {
        let (label, style) =
            if viewer.voted { ("Retirer mon vote", ButtonStyle::Secondary) } else { ("Utile", ButtonStyle::Success) };
        buttons.push(components::button(cid("vote", &plan.id), label, style).with_emoji("👍"));
    }
    if viewer.manager && may_review(viewer.me, &plan.author, status).is_ok() {
        buttons.push(components::button(cid("validate", &plan.id), "Valider", ButtonStyle::Success).with_emoji("✅"));
        buttons.push(components::button(cid("refuse", &plan.id), "Refuser", ButtonStyle::Danger).with_emoji("❌"));
    }
    if let Ok(withdrawal) = may_withdraw(viewer.me, &plan.author, status, viewer.manager) {
        let label = match withdrawal {
            Withdrawal::Delete => "Retirer ma proposition",
            Withdrawal::Retire => "Retirer",
        };
        buttons.push(components::button(cid("withdraw", &plan.id), label, ButtonStyle::Secondary).with_emoji("🗑️"));
    }
    if buttons.is_empty() { Vec::new() } else { vec![row(buttons.into_iter().map(Component::Button).collect())] }
}

/// Liste éphémère : texte, menu des catégories (`browse`), menu pour ouvrir un bon plan.
pub fn list(
    title: &str,
    plans: &[Plan],
    category: Option<Category>,
    with_categories: bool,
) -> (String, Vec<Component>) {
    let mut lines = vec![match category {
        Some(category) => format!("**{title} — {} {}**", category.emoji(), category.label()),
        None => format!("**{title}**"),
    }];
    if plans.is_empty() {
        lines.push("Rien ici pour l'instant.".to_owned());
    }
    let entries: Vec<String> = plans.iter().map(|plan| format!("• {}", plan_line(plan))).collect();
    lines.push(bounded_lines(&entries, MESSAGE_LIMIT - 200, |n| format!("… et {n} autre(s)")));
    let mut components = Vec::new();
    if with_categories {
        let mut options = vec![select_option("Toutes les catégories", "toutes")];
        options.extend(Category::ALL.iter().map(|c| {
            let mut option = select_option(c.label(), c.code());
            option.emoji = Some(components::emoji(c.emoji()));
            option.default = Some(*c) == category;
            option
        }));
        components.push(row(vec![Component::SelectMenu(string_select(cid("category", "list"), "Catégorie", options))]));
    }
    if !plans.is_empty() {
        let options = plans
            .iter()
            .take(LIST_LIMIT as usize)
            .map(|plan| {
                let mut option = select_option(truncate(&plan.title, 100), &plan.id);
                option.emoji = Some(components::emoji(plan.category().emoji()));
                option
            })
            .collect();
        components.push(row(vec![Component::SelectMenu(string_select(
            cid("open", "list"),
            "Ouvrir un bon plan",
            options,
        ))]));
    }
    (truncate(&lines.join("\n"), MESSAGE_LIMIT), components)
}

/// Libellé hors Markdown (autocomplétion).
pub fn plan_label(plan: &Plan) -> String {
    format!("{} {} ({})", plan.category().emoji(), plan.title, plan.status().label().to_lowercase())
}

/// Détail du journal pour une décision du staff.
pub fn journal(plan: &Plan) -> String {
    let mut text = format!("**{}** · {} — proposé par <@{}>", plan.title, plan.category().label(), plan.author);
    if let Some(note) = &plan.review_note {
        text.push_str(&format!(" · motif : {note}"));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discord::components::{v2_text, v2_usage};
    use crate::util::format::{V2_COMPONENT_LIMIT, V2_TEXT_LIMIT};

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

    fn validated(id: &str, votes: i64) -> Plan {
        let mut plan = Plan::sample(id, Status::Valide);
        plan.votes = votes;
        plan
    }

    #[test]
    fn the_panel_shows_the_most_useful_tips_and_what_waits() {
        let message = panel(&[validated("p1", 3)], 2);
        let text = v2_text(&message);
        assert!(text.contains("💰 **Revente au port** · 👍 3"), "{text}");
        assert!(text.contains("2 proposition(s) en attente"), "{text}");
        assert_eq!(buttons(&message), ["Parcourir", "Proposer", "À relire"]);
        let (length, count) = v2_usage(&message);
        assert!(count <= V2_COMPONENT_LIMIT && length <= V2_TEXT_LIMIT);
        let empty = v2_text(&panel(&[], 0));
        assert!(empty.contains("propose le premier") && !empty.contains("en attente"), "{empty}");
    }

    #[test]
    fn each_person_sees_the_buttons_they_may_use() {
        let tip = validated("p1", 1);
        let member = Viewer { me: "u2", manager: false, voted: false };
        assert_eq!(buttons(&plan_buttons(&tip, member)), ["Utile"]);
        assert_eq!(buttons(&plan_buttons(&tip, Viewer { voted: true, ..member })), ["Retirer mon vote"]);
        assert!(plan_buttons(&tip, Viewer { me: "u1", ..member }).is_empty(), "l'auteur ne vote pas pour lui");
        assert_eq!(buttons(&plan_buttons(&tip, Viewer { manager: true, ..member })), ["Retirer", "Utile"]);
        let waiting = Plan::sample("p2", Status::EnAttente);
        let staff = Viewer { me: "u9", manager: true, voted: false };
        assert_eq!(buttons(&plan_buttons(&waiting, staff)), ["Refuser", "Valider"]);
        let author = Viewer { me: "u1", manager: true, voted: false };
        assert_eq!(buttons(&plan_buttons(&waiting, author)), ["Retirer ma proposition"], "pas de relecture de soi");
    }

    #[test]
    fn a_tip_reads_with_its_category_author_and_status() {
        let mut refused = Plan::sample("p1", Status::Refuse);
        refused.review_note = Some("Déjà connu".to_owned());
        refused.link = Some("https://x.io/a.png".to_owned());
        let text = plan_text(&refused);
        assert!(text.starts_with("## 💰 Revente au port\n"), "{text}");
        assert!(text.contains("🔗 https://x.io/a.png"), "{text}");
        assert!(text.contains("Argent et revente · proposé par <@u1>"), "{text}");
        assert!(text.contains("**Refusé** : Déjà connu"), "{text}");
        assert_eq!(
            journal(&refused),
            "**Revente au port** · Argent et revente — proposé par <@u1> · motif : Déjà connu"
        );
    }

    #[test]
    fn a_list_offers_the_categories_and_opens_each_tip() {
        let (text, components) = list("Bons plans", &[validated("p1", 2)], Some(Category::Argent), true);
        assert!(text.contains("💰 Argent et revente") && text.contains("👍 2"), "{text}");
        assert_eq!(components.len(), 2);
        let (text, components) = list("À relire", &[], None, false);
        assert!(text.contains("Rien ici"), "{text}");
        assert!(components.is_empty());
    }
}
