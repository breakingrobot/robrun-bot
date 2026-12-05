//! Rendu des cibles de raid, sans Discord ni base : fiche du forum (texte,
//! statut, boutons), panneau du forum, journal.

use super::{Status, service::Cible};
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

pub const NAMESPACE: &str = "cible";
const PANEL_COLOR: u32 = 0xd9_7a_1e;

/// `custom_id` d'un composant des cibles.
pub fn cid(action: &str, id: &str) -> String {
    encode_custom_id(NAMESPACE, action, id, None)
}

/// Texte de la fiche (premier message du fil) : emplacement, clan, statut,
/// intérêt, op, auteur, notes.
pub fn card_text(cible: &Cible, votes: usize, op_link: Option<&str>) -> String {
    let status = cible.status();
    let mut text = format!("## 🎯 {}\n📍 {}", cible.name, cible.place());
    if let Some(clan) = &cible.clan {
        text.push_str(&format!("\n🏴 Clan : {clan}"));
    }
    text.push_str(&format!("\n{} Statut : **{}**", status.emoji(), status.label()));
    text.push_str(&format!("\n👍 Intéressés : {votes}"));
    if let Some(op) = &cible.op_id {
        let op = op_link.map_or_else(|| format!("op `{op}`"), |link| format!("[voir l'op]({link})"));
        text.push_str(&format!("\n📅 Raid planifié : {op}"));
    }
    text.push_str(&format!("\n🖊️ Repérée par <@{}> <t:{}:R>", cible.created_by, cible.created_at.unix()));
    if let Some(closed) = cible.closed_at {
        text.push_str(&format!("\n🔒 Close au wipe <t:{}:f> : fiche en lecture seule.", closed.unix()));
    }
    if let Some(notes) = &cible.notes {
        let quoted: Vec<String> = notes.lines().map(|line| format!("> {line}")).collect();
        text.push_str(&format!("\n\n{}", quoted.join("\n")));
    }
    truncate(&text, MESSAGE_LIMIT)
}

/// Boutons de la fiche : statut, intérêt, modifier, renseignements, op. Rien une fois close.
pub fn card_components(cible: &Cible, votes: usize, site: Option<Component>) -> Vec<Component> {
    let mut rows = Vec::new();
    if cible.is_open() {
        let options = Status::ALL
            .iter()
            .map(|status| {
                let mut option = select_option(status.label(), status.code());
                option.emoji = Some(components::emoji(status.emoji()));
                option.default = *status == cible.status();
                option
            })
            .collect();
        rows.push(row(vec![Component::SelectMenu(string_select(cid("status", &cible.id), "Statut", options))]));
        let button = |action: &str, label: String, style, emoji: &str| {
            Component::Button(components::button(cid(action, &cible.id), label, style).with_emoji(emoji))
        };
        let mut buttons = vec![
            button("vote", format!("Intéressé ({votes})"), ButtonStyle::Primary, "👍"),
            button("edit", "Modifier".to_owned(), ButtonStyle::Secondary, "✏️"),
            button("info", "Clan et notes".to_owned(), ButtonStyle::Secondary, "📝"),
            button("op", "Lancer en op".to_owned(), ButtonStyle::Success, "📅"),
        ];
        buttons.extend(site);
        rows.push(row(buttons));
    } else if let Some(site) = site {
        rows.push(row(vec![site]));
    }
    rows
}

/// Une cible du panneau, avec le lien vers sa fiche.
pub struct Listed<'a> {
    pub cible: &'a Cible,
    pub votes: i64,
    pub link: Option<String>,
}

/// Panneau du forum : cibles ouvertes (les plus soutenues d'abord) et bouton « Nouvelle cible ».
pub fn panel(open: &[Listed<'_>]) -> Vec<Component> {
    let mut inner = vec![text_display(
        "## 🎯 Cibles de raid\nTu as repéré une base ? « Nouvelle cible » : joins tes captures, le bot ouvre sa \
         fiche ici. Statut, intérêt et op se gèrent depuis la fiche.",
    )];
    inner.push(separator());
    let lines: Vec<String> = open
        .iter()
        .map(|entry| {
            let status = entry.cible.status();
            let title = match &entry.link {
                Some(link) => format!("[{}]({link})", entry.cible.name),
                None => entry.cible.name.clone(),
            };
            format!("{} **{title}** — {} · 👍 {}", status.emoji(), entry.cible.place(), entry.votes)
        })
        .collect();
    inner.push(text_display(if lines.is_empty() {
        "Aucune cible ouverte sur les cycles en cours.".to_owned()
    } else {
        bounded_lines(&lines, TEXT_DISPLAY_LIMIT, |n| format!("… et {n} autre(s) sur le site"))
    }));
    inner.push(separator());
    inner.push(row(vec![Component::Button(
        components::button(cid("new", "panel"), "Nouvelle cible", ButtonStyle::Success).with_emoji("🎯"),
    )]));
    vec![container(Some(PANEL_COLOR), inner)]
}

/// Choix du serveur de jeu quand plusieurs cycles sont en cours.
pub fn cycle_menu(cycles: &[(String, String)]) -> Vec<Component> {
    let options = cycles.iter().take(25).map(|(id, label)| select_option(truncate(label, 100), id)).collect();
    vec![row(vec![Component::SelectMenu(string_select(cid("new-cycle", "panel"), "Serveur de jeu", options))])]
}

/// Détail du journal : nom et emplacement.
pub fn journal(cible: &Cible) -> String {
    format!("**{}** · {}", cible.name, cible.place())
}

/// Détail du journal pour un changement de statut.
pub fn journal_status(cible: &Cible) -> String {
    let status = cible.status();
    format!("**{}** · {} {}", cible.name, status.emoji(), status.label())
}
