//! Rendu des cibles de raid, sans Discord ni base : fiche du forum (texte,
//! statut, boutons), panneau du forum, journal.

use super::{Posted, Status, service::Cible};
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

/// Réponse à l'auteur d'une nouvelle cible : où est sa fiche, ou pourquoi elle manque.
pub fn creation_reply(cible: &Cible, posted: &Posted) -> String {
    let mut text = format!("🎯 Cible repérée : **{}** ({}).", cible.name, cible.place());
    text.push('\n');
    text.push_str(&match posted {
        Posted::Card(link) => format!("Fiche : {link} — ajoute le clan et tes notes depuis la fiche."),
        Posted::NoForum => {
            "Aucun forum de cibles n'est réglé : un admin le règle avec `/config cibles forum:#…`.".to_owned()
        }
        Posted::Failed { forum } => format!(
            "La fiche n'a pas pu être publiée dans <#{forum}> : vérifie les permissions du bot (`/config etat`). \
             La cible est enregistrée et visible sur le site."
        ),
    });
    text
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

#[cfg(test)]
mod tests {
    use super::*;
    use twilight_model::channel::message::component::ActionRow;

    fn rows(components: &[Component]) -> Vec<&ActionRow> {
        components
            .iter()
            .filter_map(|component| match component {
                Component::ActionRow(row) => Some(row),
                _ => None,
            })
            .collect()
    }

    fn site() -> Component {
        crate::discord::site::link_button("https://exemple.fr/cibles".to_owned(), "Sur le site")
    }

    #[test]
    fn an_open_card_offers_status_and_four_actions_plus_the_site_in_one_row() {
        let cible = Cible::sample("c1", "Entrepôt", Status::Planifiee, false);
        let card = card_components(&cible, 3, Some(site()));
        let rows = rows(&card);
        assert_eq!(rows.len(), 2);
        let Component::SelectMenu(menu) = &rows[0].components[0] else { panic!("menu de statut") };
        let chosen: Vec<&str> = menu
            .options
            .as_deref()
            .unwrap_or_default()
            .iter()
            .filter(|option| option.default)
            .map(|option| option.value.as_str())
            .collect();
        assert_eq!(chosen, ["PLANIFIEE"]);
        let labels: Vec<Option<&str>> = rows[1]
            .components
            .iter()
            .map(|component| match component {
                Component::Button(button) => button.label.as_deref(),
                _ => None,
            })
            .collect();
        assert_eq!(
            labels,
            [Some("Intéressé (3)"), Some("Modifier"), Some("Clan et notes"), Some("Lancer en op"), Some("Sur le site")]
        );
        assert!(rows.iter().all(|row| row.components.len() <= 5), "5 composants par ligne au plus");
    }

    #[test]
    fn a_closed_card_keeps_only_the_site_link() {
        let closed = Cible::sample("c1", "Entrepôt", Status::Raidee, true);
        assert!(card_components(&closed, 3, None).is_empty());
        let card = card_components(&closed, 3, Some(site()));
        let rows = rows(&card);
        assert_eq!((rows.len(), rows[0].components.len()), (1, 1));
        assert!(matches!(&rows[0].components[0], Component::Button(button) if button.url.is_some()));
    }

    /// Textes de tous les `TextDisplay` d'un panneau.
    fn texts(components: &[Component]) -> String {
        let Some(Component::Container(container)) = components.first() else { panic!("conteneur") };
        container
            .components
            .iter()
            .filter_map(|component| match component {
                Component::TextDisplay(text) => Some(text.content.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn the_panel_lists_open_targets_with_their_card_and_one_new_button() {
        let entrepot = Cible::sample("c1", "Entrepôt", Status::Reperee, false);
        let silo = Cible::sample("c2", "Silo", Status::Planifiee, false);
        let open = [
            Listed { cible: &entrepot, votes: 4, link: Some("https://discord.com/channels/g1/7".to_owned()) },
            Listed { cible: &silo, votes: 0, link: None },
        ];
        let panel = panel(&open);
        let text = texts(&panel);
        assert!(
            text.contains(
                "🔎 **[Entrepôt](https://discord.com/channels/g1/7)** — District 3 · colonie 12 · terrain 7B · 👍 4"
            ),
            "{text}"
        );
        assert!(text.contains("📅 **Silo** — "), "{text}");
        let Some(Component::Container(container)) = panel.first() else { panic!("conteneur") };
        let buttons: Vec<&ActionRow> = container
            .components
            .iter()
            .filter_map(|component| match component {
                Component::ActionRow(row) => Some(row),
                _ => None,
            })
            .collect();
        assert_eq!(buttons.len(), 1);
        assert_eq!(buttons[0].components.len(), 1, "« Nouvelle cible » seul");
        assert!(texts(&super::panel(&[])).contains("Aucune cible ouverte sur les cycles en cours."));
    }

    #[test]
    fn the_author_learns_where_the_card_went_or_why_it_did_not() {
        let cible = Cible::sample("c1", "Entrepôt", Status::Reperee, false);
        let link = "https://discord.com/channels/g1/7".to_owned();
        assert_eq!(
            creation_reply(&cible, &Posted::Card(link)),
            "🎯 Cible repérée : **Entrepôt** (District 3 · colonie 12 · terrain 7B).\n\
             Fiche : https://discord.com/channels/g1/7 — ajoute le clan et tes notes depuis la fiche."
        );
        assert!(
            creation_reply(&cible, &Posted::NoForum)
                .ends_with("\nAucun forum de cibles n'est réglé : un admin le règle avec `/config cibles forum:#…`.")
        );
        assert!(creation_reply(&cible, &Posted::Failed { forum: "99".to_owned() }).ends_with(
            "\nLa fiche n'a pas pu être publiée dans <#99> : vérifie les permissions du bot (`/config etat`). \
             La cible est enregistrée et visible sur le site."
        ));
    }
}
