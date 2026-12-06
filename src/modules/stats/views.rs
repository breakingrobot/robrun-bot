//! Rendu du panneau des classements, sans Discord ni base : panneau public
//! (Components V2), vue éphémère « Cycle / Tous les temps », formulaire des
//! années de prison.

use super::{
    Category, Ranked,
    commands::{collective_line, lowercase},
    service::Collective,
};
use crate::{
    discord::components::{self, ButtonExt as _, container, row, separator, text_displays},
    util::{
        format::{MESSAGE_LIMIT, bounded_lines, truncate},
        ids::encode_custom_id,
    },
};
use twilight_model::channel::message::{Component, component::ButtonStyle};

pub const NAMESPACE: &str = "stats";
/// Rangs montrés de chaque catégorie sur le panneau : le podium, ex æquo compris.
pub const PANEL_TOP: usize = 3;
/// Lignes au plus par catégorie ; les autres ex æquo du podium sont comptés.
pub const PANEL_LINES: usize = 4;
/// Ex æquo nommés dans une distinction rappelée ; les autres sont comptés.
pub const AWARD_NAMES: usize = 3;
const ACCENT: u32 = 0xf1_c4_0f;

/// `custom_id` d'un composant des stats. `id` : `panel` (panneau public) ou
/// `vue` (réponse éphémère).
pub fn cid(action: &str, id: &str) -> String {
    encode_custom_id(NAMESPACE, action, id, None)
}

/// Ce que montre le panneau (ou la vue éphémère).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Board {
    /// `Cycle EU-0 1810 · Burning Peak` ou `Tous les temps`.
    pub period: String,
    /// Tous les temps (vue éphémère) plutôt que le cycle.
    pub all_time: bool,
    /// Un cycle est ouvert (sinon le cycle montré est le dernier clos).
    pub running: bool,
    /// Classement de chaque catégorie, membres actuels du clan seulement.
    pub boards: Vec<(Category, Vec<Ranked>)>,
    pub collective: Collective,
    /// Distinctions du dernier cycle clos (libellé, lignes du bilan).
    pub previous: Option<(String, Vec<String>)>,
}

/// Place sur le podium : 🥇 🥈 🥉, puis le rang (ex æquo compris).
fn place(rank: usize) -> String {
    match rank {
        1 => "🥇".to_owned(),
        2 => "🥈".to_owned(),
        3 => "🥉".to_owned(),
        _ => format!("{rank}."),
    }
}

/// Une catégorie : son titre puis son podium. Mentions sans ping : le message
/// n'autorise aucune mention.
fn category_block(category: Category, lines: &[Ranked], all_time: bool) -> String {
    let mut block = format!("**{} {}**", category.emoji(), category.label());
    if category.all_time_only() && !all_time {
        block.push_str(" · tous les temps");
    }
    if lines.is_empty() {
        block.push_str("\n-# Personne pour l'instant.");
    }
    let podium: Vec<&Ranked> = lines.iter().take_while(|line| line.rank <= PANEL_TOP).collect();
    for line in podium.iter().take(PANEL_LINES) {
        block.push_str(&format!("\n{} <@{}> — {}", place(line.rank), line.user, category.display(line.value)));
    }
    match podium.len().saturating_sub(PANEL_LINES) {
        0 => {}
        rest => block.push_str(&format!("\n-# … et {rest} ex æquo")),
    }
    block
}

/// Texte du panneau, au plus 2000 octets (message éphémère, et majorant des
/// limites Components V2) : les distinctions prennent la place qui reste.
pub fn board_markdown(board: &Board) -> String {
    let closed = if board.all_time || board.running { "" } else { " (clos)" };
    let mut parts = vec![format!("## 🏆 Classements du clan\n**{}**{closed}", truncate(&board.period, 100))];
    parts.extend(board.boards.iter().map(|(category, lines)| category_block(*category, lines, board.all_time)));
    parts.push(format!("### 🏁 Résultats du clan\n{}", collective_line(&board.collective)));
    parts.push(format!(
        "-# Membres actuels du clan seulement. ⚡ médiane des délais de « J'arrive », dès {} défenses.",
        super::MIN_DEFENSES_FOR_SPEED
    ));
    let mut text = parts.join("\n");
    if let Some((label, awards)) = board.previous.as_ref().filter(|(_, awards)| !awards.is_empty()) {
        let title = format!("\n### 🎖️ Distinctions du {}\n", lowercase(&truncate(label, 100)));
        let budget = MESSAGE_LIMIT.saturating_sub(text.len() + title.len());
        // Lignes entières (déjà résumées) : une mention n'est jamais coupée.
        let section = bounded_lines(awards, budget, |n| format!("… et {n} autre(s)"));
        if !section.is_empty() && text.len() + title.len() + section.len() <= MESSAGE_LIMIT {
            text.push_str(&title);
            text.push_str(&section);
        }
    }
    text
}

fn button(action: &str, id: &str, label: &str, emoji: &str, style: ButtonStyle) -> Component {
    Component::Button(components::button(cid(action, id), label, style).with_emoji(emoji))
}

/// Panneau public : texte et boutons (`site` : « Ouvrir sur le site », s'il est configuré).
pub fn panel(board: &Board, site: Option<Component>) -> Vec<Component> {
    let mut inner = text_displays(&board_markdown(board));
    inner.push(separator());
    let mut buttons = vec![
        button("tout", "panel", "Tous les temps", "📜", ButtonStyle::Secondary),
        button("fiche", "panel", "Ma fiche", "📊", ButtonStyle::Primary),
        button("prison", "panel", "Déclarer mes années de prison", "⛓️", ButtonStyle::Secondary),
    ];
    buttons.extend(site);
    inner.push(row(buttons));
    vec![container(Some(ACCENT), inner)]
}

/// Vue éphémère : le texte et le bouton qui bascule vers l'autre période.
pub fn view(board: &Board) -> (String, Vec<Component>) {
    let toggle = if board.all_time {
        let label = if board.running { "Cycle en cours" } else { "Dernier cycle" };
        button("cycle", "vue", label, "🔁", ButtonStyle::Secondary)
    } else {
        button("tout", "vue", "Tous les temps", "📜", ButtonStyle::Secondary)
    };
    (board_markdown(board), vec![row(vec![toggle])])
}

/// Clic sur un composant des stats, lu dans son `custom_id` (qui vient du
/// client : tout le reste est refusé).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click<'a> {
    /// Classements d'une période ; `in_place` : remplace la vue éphémère
    /// cliquée plutôt que d'en ouvrir une.
    Period {
        all_time: bool,
        in_place: bool,
    },
    Sheet,
    /// Ouvre le formulaire des années de prison.
    Declare,
    /// Formulaire des années de prison envoyé, pour ce cycle (revérifié à l'envoi).
    Declared {
        cycle: &'a str,
    },
}

/// `custom_id` du formulaire des années de prison : le cycle visé.
pub fn declare_modal_id(cycle: &str) -> String {
    cid("prison-modal", cycle)
}

pub fn click<'a>(action: &str, id: &'a str) -> Option<Click<'a>> {
    if action == "prison-modal" {
        let plausible = !id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_alphanumeric());
        return plausible.then_some(Click::Declared { cycle: id });
    }
    let in_place = match id {
        "panel" => false,
        "vue" => true,
        _ => return None,
    };
    Some(match (action, in_place) {
        ("tout", _) => Click::Period { all_time: true, in_place },
        ("cycle", _) => Click::Period { all_time: false, in_place },
        ("fiche", false) => Click::Sheet,
        ("prison", false) => Click::Declare,
        _ => return None,
    })
}

/// Champ du formulaire des années de prison.
pub const YEARS_FIELD: &str = "annees";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discord::components::{v2_text, v2_usage};
    use crate::util::format::{MESSAGE_LIMIT, V2_COMPONENT_LIMIT, V2_TEXT_LIMIT};

    fn podium(category: Category, users: &[(&str, i64)]) -> (Category, Vec<Ranked>) {
        let lines = users
            .iter()
            .enumerate()
            .map(|(index, (user, value))| Ranked { rank: index + 1, user: (*user).to_owned(), value: *value })
            .collect();
        (category, lines)
    }

    fn sample() -> Board {
        Board {
            period: "Cycle EU-0 1810".to_owned(),
            all_time: false,
            running: true,
            boards: vec![
                podium(Category::TempsDeJeu, &[("u1", 7200), ("u2", 3600), ("u3", 1800), ("u4", 60)]),
                podium(Category::Assiduite, &[("u2", 3)]),
                (Category::Defenses, Vec::new()),
                (Category::Reactivite, Vec::new()),
                podium(Category::Prison, &[("u3", 40)]),
                podium(Category::TempsSteam, &[("u1", 90 * 3600)]),
            ],
            collective: Collective { ops_won: 2, alerts_repelled: 1, ..Collective::default() },
            previous: Some(("Cycle EU-0 1809".to_owned(), vec!["🛡️ **Rempart** — <@u2> (3 défenses)".to_owned()])),
        }
    }

    /// Boutons de toutes les lignes : (custom_id ou adresse, libellé).
    fn buttons(components: &[Component]) -> Vec<Vec<(String, String)>> {
        let mut rows = Vec::new();
        for component in components {
            match component {
                Component::Container(inner) => rows.extend(buttons(&inner.components)),
                Component::ActionRow(line) => rows.push(
                    line.components
                        .iter()
                        .filter_map(|c| match c {
                            Component::Button(b) => Some((
                                b.custom_id.clone().or_else(|| b.url.clone()).unwrap_or_default(),
                                b.label.clone().unwrap_or_default(),
                            )),
                            _ => None,
                        })
                        .collect(),
                ),
                _ => {}
            }
        }
        rows
    }

    #[test]
    fn the_panel_shows_the_podium_of_each_category_the_clan_results_and_the_last_awards() {
        let components = panel(&sample(), None);
        let text = v2_text(&components);
        assert!(text.contains("Cycle EU-0 1810"), "{text}");
        assert!(text.contains("**⏱️ Temps de jeu**\n🥇 <@u1> — 2 h 00 min\n🥈 <@u2> — 1 h 00 min\n🥉 <@u3>"), "{text}");
        assert!(!text.contains("<@u4>"), "le podium seulement : {text}");
        assert!(text.contains("**📋 Assiduité aux ops**\n🥇 <@u2> — 3 ops"), "{text}");
        assert!(text.contains("**🛡️ Défenses rejointes**\n-# Personne pour l'instant."), "{text}");
        assert!(text.contains("**🎮 Temps total Steam** · tous les temps\n🥇 <@u1> — 90 h 00 min"), "{text}");
        assert!(text.contains("Ops : 2 réussie(s), 0 échouée(s) · Alertes : 1 repoussée(s)"), "{text}");
        assert!(text.contains("Distinctions du cycle EU-0 1809\n🛡️ **Rempart** — <@u2> (3 défenses)"), "{text}");
    }

    #[test]
    fn the_panel_buttons_fit_on_one_row_and_carry_what_the_click_needs() {
        let site = crate::discord::site::link_button("https://bot.example/x".into(), crate::discord::site::LABEL);
        let rows = buttons(&panel(&sample(), Some(site)));
        assert_eq!(
            rows,
            [vec![
                ("stats:tout:panel".to_owned(), "Tous les temps".to_owned()),
                ("stats:fiche:panel".to_owned(), "Ma fiche".to_owned()),
                ("stats:prison:panel".to_owned(), "Déclarer mes années de prison".to_owned()),
                ("https://bot.example/x".to_owned(), "Ouvrir sur le site".to_owned()),
            ]]
        );
        let without_site = buttons(&panel(&sample(), None));
        assert_eq!(without_site[0].len(), 3);
    }

    #[test]
    fn the_ephemeral_view_toggles_between_the_cycle_and_all_time() {
        let (text, components) = view(&sample());
        assert!(text.contains("Cycle EU-0 1810") && text.contains("Distinctions"), "{text}");
        assert_eq!(buttons(&components), [vec![("stats:tout:vue".to_owned(), "Tous les temps".to_owned())]]);
        let all_time = Board { period: "Tous les temps".to_owned(), all_time: true, previous: None, ..sample() };
        let (text, components) = view(&all_time);
        assert!(text.contains("**Tous les temps**") && !text.contains("Distinctions"), "{text}");
        assert!(!text.contains("· tous les temps"), "déjà tous les temps : {text}");
        assert_eq!(buttons(&components), [vec![("stats:cycle:vue".to_owned(), "Cycle en cours".to_owned())]]);
        let after_wipe = Board { running: false, ..all_time };
        let (_, components) = view(&after_wipe);
        assert_eq!(buttons(&components)[0][0].1, "Dernier cycle", "aucun cycle ouvert");
        let closed = Board { running: false, ..sample() };
        assert!(view(&closed).0.contains("**Cycle EU-0 1810** (clos)"));
    }

    #[test]
    fn ties_on_the_podium_are_all_kept_up_to_a_cap() {
        let tie = |rank, user: &str| Ranked { rank, user: user.to_owned(), value: 60 };
        let crowded = vec![tie(1, "a"), tie(2, "b"), tie(2, "c"), tie(2, "d"), tie(2, "e"), tie(2, "f"), tie(7, "g")];
        let board = Board { boards: vec![(Category::Defenses, crowded)], previous: None, ..sample() };
        let text = board_markdown(&board);
        assert!(text.contains("🥇 <@a>") && text.contains("🥈 <@b>") && text.contains("🥈 <@d>"), "{text}");
        assert!(!text.contains("<@e>") && text.contains("-# … et 2 ex æquo"), "{text}");
        assert!(!text.contains("<@g>"), "hors du podium : {text}");
        let third = vec![tie(1, "a"), tie(2, "b"), tie(3, "c"), tie(3, "d")];
        let board = Board { boards: vec![(Category::Defenses, third)], previous: None, ..sample() };
        let text = board_markdown(&board);
        assert!(text.contains("🥉 <@c>") && text.contains("🥉 <@d>") && !text.contains("ex æquo"), "{text}");
    }

    #[test]
    fn only_known_clicks_are_accepted() {
        assert_eq!(click("tout", "panel"), Some(Click::Period { all_time: true, in_place: false }));
        assert_eq!(click("cycle", "vue"), Some(Click::Period { all_time: false, in_place: true }));
        assert_eq!(click("fiche", "panel"), Some(Click::Sheet));
        assert_eq!(click("prison", "panel"), Some(Click::Declare));
        assert_eq!(click("prison-modal", "c0abc9"), Some(Click::Declared { cycle: "c0abc9" }));
        assert_eq!(click("prison-modal", "c0:x"), None, "cycle forgé");
        assert_eq!(declare_modal_id("c0abc9"), "stats:prison-modal:c0abc9");
        assert_eq!(click("fiche", "123"), None, "identifiant forgé");
        assert_eq!(click("supprimer", "panel"), None);
        assert_eq!(click("prison", "vue"), None);
    }

    #[test]
    fn the_longest_panel_still_fits_discord() {
        let id = |n: usize| format!("{}", 100_000_000_000_000_000_u64 + n as u64);
        let ids: Vec<String> = (0..30).map(id).collect();
        // Toute la catégorie ex æquo en tête : le plafond de lignes joue.
        let full = |category| {
            let lines =
                ids.iter().map(|user| Ranked { rank: 1, user: user.clone(), value: 999_999_999 }).collect::<Vec<_>>();
            (category, lines)
        };
        let names: Vec<String> = ids.iter().take(AWARD_NAMES).map(|u| format!("<@{u}>")).collect();
        let awards = (0..5)
            .map(|_| format!("⏱️ **Pilier du serveur** — {} et 27 autres (99999 h 59 min)", names.join(", ")))
            .collect();
        let board = Board {
            period: format!("Cycle {}", "X".repeat(200)),
            all_time: false,
            running: true,
            boards: Category::ALL.into_iter().map(full).collect(),
            collective: Collective { ops_won: 99_999, ..Collective::default() },
            previous: Some((format!("Cycle {}", "Y".repeat(200)), awards)),
        };
        let components = panel(&board, None);
        let (text, count) = v2_usage(&components);
        assert!(text <= V2_TEXT_LIMIT && count <= V2_COMPONENT_LIMIT, "{text} octets, {count} composants");
        let (ephemeral, _) = view(&board);
        assert!(crate::util::format::len16(&ephemeral) <= MESSAGE_LIMIT, "{}", ephemeral.len());
        assert!(ephemeral.contains("… et 26 ex æquo"), "le podium passe avant les distinctions");
        let whole = |text: &str| {
            text.split("<@").skip(1).all(|rest| rest.split_once('>').is_some_and(|(id, _)| id.parse::<u64>().is_ok()))
        };
        assert!(whole(&ephemeral) && whole(&v2_text(&components)), "aucune mention coupée");
    }
}
