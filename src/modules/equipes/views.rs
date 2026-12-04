//! Rendu des équipes, sans Discord ni base : panneau permanent (Components V2)
//! et réponses éphémères (texte et composants classiques).

use super::service::{Role, TITULAIRES_MAX, Team};
use crate::{
    discord::components::{
        self, ButtonExt as _, container, row, select_option, separator, string_select, text_display,
    },
    util::{
        format::{MESSAGE_LIMIT, TEXT_DISPLAY_LIMIT, V2_TEXT_LIMIT, bounded_lines, mention, truncate},
        ids::encode_custom_id,
    },
};
use std::collections::HashMap;
use twilight_model::channel::message::{
    Component,
    component::{ButtonStyle, SelectMenuOption},
};

pub const NAMESPACE: &str = "equipe";
/// Couleur du panneau.
const PANEL_COLOR: u32 = 0x2b_8a_3e;
/// Options d'un menu déroulant (limite Discord).
const SELECT_MAX: usize = 25;

/// Cycle en cours, tel qu'affiché.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CycleView {
    pub id: String,
    /// « EU-0 1810 · Nom du serveur ».
    pub label: String,
}

impl CycleView {
    pub fn new(id: &str, server_id: &str, server_name: Option<&str>) -> Self {
        let label = match server_name {
            Some(name) if !name.trim().is_empty() => format!("{server_id} · {}", name.trim()),
            _ => server_id.to_owned(),
        };
        Self { id: id.to_owned(), label }
    }
}

/// Équipes et réserve d'un cycle en cours.
#[derive(Clone, Debug)]
pub struct CycleBoard {
    pub cycle: CycleView,
    pub teams: Vec<Team>,
    pub reserve: Vec<String>,
}

/// `custom_id` d'un composant des équipes.
pub fn cid(action: &str, id: &str) -> String {
    encode_custom_id(NAMESPACE, action, id, None)
}

/// Couleur lisible : `#FF8800`.
pub fn color_hex(color: u32) -> String {
    format!("#{color:06X}")
}

/// Lit une couleur saisie (`#FF8800`, `ff8800`) ; vide : pas de couleur.
/// `Err` si la saisie n'est pas une couleur.
pub fn parse_color(raw: &str) -> Result<Option<u32>, ()> {
    let hex = raw.trim().trim_start_matches('#');
    if hex.is_empty() {
        return Ok(None);
    }
    if hex.len() != 6 {
        return Err(());
    }
    u32::from_str_radix(hex, 16).map(Some).map_err(|_| ())
}

/// Membre avec son créneau habituel s'il en a donné un.
fn with_slot(user: &str, slots: &HashMap<String, String>) -> String {
    match slots.get(user) {
        Some(slot) => format!("{} ({slot})", mention(user)),
        None => mention(user),
    }
}

/// Liste de membres bornée à `budget` octets.
fn people(users: &[String], slots: &HashMap<String, String>, budget: usize) -> String {
    if users.is_empty() {
        return "personne".to_owned();
    }
    let parts: Vec<String> = users.iter().map(|user| with_slot(user, slots)).collect();
    // Une liste sur une ligne : les morceaux sont joints par des virgules.
    bounded_lines(&parts, budget, |left| format!("et {left} autre{}", if left > 1 { "s" } else { "" }))
        .replace('\n', ", ")
}

/// Bloc d'une équipe : nom, couleur, capitaine, titulaires, remplaçants.
pub fn team_block(team: &Team, slots: &HashMap<String, String>) -> String {
    let titulaires: Vec<String> =
        team.members.iter().filter(|m| m.role == Role::Titulaire).map(|m| m.user_id.clone()).collect();
    let remplacants: Vec<String> =
        team.members.iter().filter(|m| m.role == Role::Remplacant).map(|m| m.user_id.clone()).collect();
    let color = team.color.map(|c| format!(" `{}`", color_hex(c))).unwrap_or_default();
    let mut block = format!(
        "**{}**{color} · capitaine {}\nTitulaires {}/{TITULAIRES_MAX} : {}",
        team.name,
        mention(&team.captain_id),
        titulaires.len(),
        people(&titulaires, slots, 400)
    );
    if !remplacants.is_empty() {
        block.push_str(&format!("\nRemplaçants : {}", people(&remplacants, slots, 300)));
    }
    block
}

/// Texte d'un cycle dans le panneau, borné à `budget` octets.
fn cycle_text(board: &CycleBoard, slots: &HashMap<String, String>, budget: usize) -> String {
    let header = format!("### 🗺️ {}", board.cycle.label);
    let reserve = format!("**Réserve** : {}", people(&board.reserve, slots, 300));
    let teams_budget = budget.saturating_sub(header.len() + reserve.len() + 2);
    let blocks: Vec<String> = board.teams.iter().map(|team| team_block(team, slots)).collect();
    let teams = if blocks.is_empty() {
        "Aucune équipe pour l'instant : crée la tienne avec **Créer**.".to_owned()
    } else {
        bounded_lines(&blocks, teams_budget, |left| {
            format!("… et {left} autre{} équipe{0} (voir le site)", if left > 1 { "s" } else { "" })
        })
    };
    format!("{header}\n{teams}\n{reserve}")
}

/// Boutons du panneau.
fn panel_buttons() -> Vec<Component> {
    let button = |action: &str, label: &str, style, emoji: &str| {
        Component::Button(components::button(cid(action, "panel"), label, style).with_emoji(emoji))
    };
    vec![
        row(vec![
            button("join", "Rejoindre", ButtonStyle::Success, "➕"),
            button("leave", "Quitter", ButtonStyle::Secondary, "🚪"),
            button("create", "Créer", ButtonStyle::Primary, "🛡️"),
            button("mine", "Mon équipe", ButtonStyle::Secondary, "👥"),
            button("reserve", "Réserve", ButtonStyle::Secondary, "🪑"),
        ]),
        row(vec![
            button("slot", "Mon créneau", ButtonStyle::Secondary, "🕘"),
            button("staff", "Staff", ButtonStyle::Danger, "🛠️"),
        ]),
    ]
}

pub const NO_CYCLE: &str =
    "Aucun cycle en cours : les équipes ouvriront quand un lead aura déclaré le serveur du clan.";

/// Panneau des équipes : un encadré par serveur Discord, pour tous les cycles en cours.
pub fn panel(boards: &[CycleBoard], slots: &HashMap<String, String>) -> Vec<Component> {
    let mut inner = vec![text_display(
        "## 👥 Équipes\nTrois titulaires et un capitaine par équipe, autant de remplaçants que voulu. \
         Sans équipe ? Inscris-toi à la réserve. Il faut un compte Steam lié pour s'inscrire.",
    )];
    if boards.is_empty() {
        inner.push(separator());
        inner.push(text_display(NO_CYCLE));
    }
    // Le texte total d'un message V2 est borné : chaque cycle a sa part.
    let budget = (V2_TEXT_LIMIT - 400) / boards.len().max(1);
    for board in boards {
        inner.push(separator());
        inner.push(text_display(cycle_text(board, slots, budget.min(TEXT_DISPLAY_LIMIT))));
    }
    inner.push(separator());
    inner.extend(panel_buttons());
    vec![container(Some(PANEL_COLOR), inner)]
}

/// Réponse éphémère : un texte et des lignes de composants classiques.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ephemeral {
    pub content: String,
    pub components: Vec<Component>,
}

impl Ephemeral {
    fn new(content: String, components: Vec<Component>) -> Self {
        Self { content: truncate(&content, MESSAGE_LIMIT), components }
    }
}

/// Libellé d'option : 100 caractères au plus.
fn option(label: &str, value: String) -> SelectMenuOption {
    select_option(truncate(label, 100), value)
}

fn select(action: &str, id: &str, placeholder: &str, mut options: Vec<SelectMenuOption>) -> Option<Component> {
    if options.is_empty() {
        return None;
    }
    options.truncate(SELECT_MAX);
    Some(row(vec![Component::SelectMenu(string_select(cid(action, id), placeholder, options))]))
}

/// Équipe et cycle qu'elle suit, pour les menus.
pub struct Listed<'a> {
    pub cycle: &'a CycleView,
    pub team: &'a Team,
}

/// Toutes les équipes des cycles en cours.
pub fn listed(boards: &[CycleBoard]) -> Vec<Listed<'_>> {
    boards.iter().flat_map(|b| b.teams.iter().map(move |team| Listed { cycle: &b.cycle, team })).collect()
}

/// Nom d'équipe, avec le serveur de jeu s'il y a plusieurs cycles.
fn team_label(entry: &Listed<'_>, several_cycles: bool) -> String {
    if several_cycles { format!("{} — {}", entry.team.name, entry.cycle.label) } else { entry.team.name.clone() }
}

/// « Rejoindre » : une équipe comme titulaire (places libres seulement), ou comme remplaçant.
pub fn join_menu(boards: &[CycleBoard], user: &str) -> Ephemeral {
    let several = boards.len() > 1;
    let entries = listed(boards);
    let not_in = |entry: &&Listed<'_>| !entry.team.members.iter().any(|m| m.user_id == user);
    let titulaire: Vec<SelectMenuOption> = entries
        .iter()
        .filter(|entry| {
            let seats = entry.team.members.iter().filter(|m| m.role == Role::Titulaire).count() as i64;
            seats < TITULAIRES_MAX && !entry.team.members.iter().any(|m| m.user_id == user && m.role == Role::Titulaire)
        })
        .map(|entry| option(&team_label(entry, several), entry.team.id.clone()))
        .collect();
    let remplacant: Vec<SelectMenuOption> =
        entries.iter().filter(not_in).map(|entry| option(&team_label(entry, several), entry.team.id.clone())).collect();
    if entries.is_empty() {
        return Ephemeral::new(
            "Aucune équipe à rejoindre pour l'instant : crée la tienne avec **Créer**.".into(),
            vec![],
        );
    }
    let components: Vec<Component> = [
        select("join-t", "pick", "Rejoindre comme titulaire…", titulaire),
        select("join-r", "pick", "Rejoindre comme remplaçant…", remplacant),
    ]
    .into_iter()
    .flatten()
    .collect();
    if components.is_empty() {
        return Ephemeral::new("Tu fais déjà partie de toutes les équipes.".into(), vec![]);
    }
    Ephemeral::new(
        "Choisis ton équipe. Titulaire d'une seule équipe par serveur de jeu, remplaçant d'autant que tu veux.".into(),
        components,
    )
}

/// Menu des équipes d'un membre (pour « Quitter »).
pub fn leave_menu(mine: &[Listed<'_>], several_cycles: bool) -> Ephemeral {
    let options = mine.iter().map(|entry| option(&team_label(entry, several_cycles), entry.team.id.clone())).collect();
    Ephemeral::new(
        "Quelle équipe quittes-tu ?".into(),
        select("leave-pick", "pick", "Équipe à quitter…", options).into_iter().collect(),
    )
}

/// Menu des cycles en cours, pour une action qui en vise un (réserve…).
pub fn cycle_menu(action: &str, prompt: &str, cycles: &[CycleView]) -> Ephemeral {
    let options = cycles.iter().map(|cycle| option(&cycle.label, cycle.id.clone())).collect();
    Ephemeral::new(prompt.to_owned(), select(action, "pick", "Serveur de jeu…", options).into_iter().collect())
}

/// Nom affiché d'un membre, à défaut son identifiant.
fn name_of<'a>(names: &'a HashMap<String, String>, user: &'a str) -> &'a str {
    names.get(user).map_or(user, String::as_str)
}

/// Options « équipe : membre » pour nommer un capitaine ou retirer un membre.
fn member_options(teams: &[&Team], skip_captain: bool, names: &HashMap<String, String>) -> Vec<SelectMenuOption> {
    let several = teams.len() > 1;
    teams
        .iter()
        .flat_map(|team| {
            team.members.iter().filter(move |m| !(skip_captain && m.user_id == team.captain_id)).map(move |m| {
                let place = if m.role == Role::Titulaire { "titulaire" } else { "remplaçant" };
                let name = name_of(names, &m.user_id);
                let label =
                    if several { format!("{} — {name} ({place})", team.name) } else { format!("{name} ({place})") };
                option(&label, format!("{}:{}", team.id, m.user_id))
            })
        })
        .collect()
}

/// « Mon équipe » : les équipes du membre, et les gestes du capitaine.
pub fn my_teams(
    mine: &[Listed<'_>],
    user: &str,
    slots: &HashMap<String, String>,
    names: &HashMap<String, String>,
) -> Ephemeral {
    if mine.is_empty() {
        return Ephemeral::new(
            "Tu n'es dans aucune équipe d'un cycle en cours. Rejoins-en une avec **Rejoindre**, ou inscris-toi à la \
             **Réserve**."
                .into(),
            vec![],
        );
    }
    let several = mine.iter().any(|entry| entry.cycle.id != mine[0].cycle.id);
    let blocks: Vec<String> = mine
        .iter()
        .map(|entry| {
            let block = team_block(entry.team, slots);
            if several { format!("🗺️ {}\n{block}", entry.cycle.label) } else { block }
        })
        .collect();
    let mut content = blocks.join("\n\n");
    let captained: Vec<&Team> = mine.iter().map(|entry| entry.team).filter(|team| team.captain_id == user).collect();
    let mut components = Vec::new();
    if !captained.is_empty() {
        content.push_str("\n\nTu es capitaine : renomme ton équipe, passe le brassard ou retire un membre.");
        let edits: Vec<Component> = captained
            .iter()
            .take(5)
            .map(|team| {
                let label = if captained.len() > 1 {
                    format!("Modifier {}", team.name)
                } else {
                    "Modifier nom et couleur".into()
                };
                Component::Button(
                    components::button(cid("edit", &team.id), truncate(&label, 80), ButtonStyle::Primary)
                        .with_emoji("✏️"),
                )
            })
            .collect();
        components.push(row(edits));
        components.extend(select("captain", "pick", "Nommer capitaine…", member_options(&captained, true, names)));
        let removable: Vec<SelectMenuOption> = member_options(&captained, false, names)
            .into_iter()
            .filter(|o| !o.value.ends_with(&format!(":{user}")))
            .collect();
        components.extend(select("remove", "pick", "Retirer un membre…", removable));
    }
    Ephemeral::new(content, components)
}

/// « Staff » : compléter, reconduire, supprimer, nommer le capitaine, retirer un membre.
/// `renewable` : cycles en cours précédés d'un autre cycle, dont les équipes peuvent y être reconduites.
pub fn staff_menu(boards: &[CycleBoard], renewable: &[String], names: &HashMap<String, String>) -> Ephemeral {
    if boards.is_empty() {
        return Ephemeral::new("Aucun cycle en cours : rien à gérer pour l'instant.".into(), vec![]);
    }
    let several = boards.len() > 1;
    let mut buttons = vec![Component::Button(
        components::button(cid("autofill", "all"), "Compléter automatiquement", ButtonStyle::Primary).with_emoji("🧩"),
    )];
    for board in boards.iter().filter(|board| renewable.contains(&board.cycle.id)).take(4) {
        let label = if several {
            format!("Reconduire vers {}", board.cycle.label)
        } else {
            "Reconduire le cycle précédent".into()
        };
        buttons.push(Component::Button(
            components::button(cid("renew", &board.cycle.id), truncate(&label, 80), ButtonStyle::Secondary)
                .with_emoji("🔁"),
        ));
    }
    let entries = listed(boards);
    let teams: Vec<&Team> = entries.iter().map(|entry| entry.team).collect();
    let delete = entries.iter().map(|entry| option(&team_label(entry, several), entry.team.id.clone())).collect();
    let mut components = vec![row(buttons)];
    components.extend(select("delete", "pick", "Supprimer une équipe…", delete));
    components.extend(select("captain", "pick", "Nommer le capitaine…", member_options(&teams, true, names)));
    components.extend(select("remove", "pick", "Retirer un membre…", member_options(&teams, false, names)));
    let mut content =
        "Gestion des équipes. La complétion place la réserve sur les places de titulaire libres.".to_owned();
    if !renewable.is_empty() {
        content.push_str("\nReconduire recrée à l'identique les équipes du cycle précédent du même serveur Discord.");
    }
    Ephemeral::new(content, components)
}

/// Confirmation de suppression d'une équipe.
pub fn confirm_delete(team: &Team) -> Ephemeral {
    Ephemeral::new(
        format!("Supprimer l'équipe **{}** ? Son vocal et son fil seront supprimés aussi.", team.name),
        vec![row(vec![Component::Button(
            components::button(cid("delete-ok", &team.id), "Supprimer", ButtonStyle::Danger).with_emoji("🗑️"),
        )])],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discord::components::{v2_text, v2_usage};
    use crate::modules::equipes::service::Member;
    use crate::util::format::V2_COMPONENT_LIMIT;

    fn member(user: &str, role: Role) -> Member {
        Member { user_id: user.into(), role }
    }

    fn team(id: &str, name: &str, captain: &str, members: Vec<Member>) -> Team {
        Team {
            id: id.into(),
            cycle_id: "c1".into(),
            name: name.into(),
            color: None,
            captain_id: captain.into(),
            voice_channel_id: None,
            thread_id: None,
            members,
        }
    }

    fn alpha() -> Team {
        Team {
            color: Some(0xFF8800),
            ..team(
                "t1",
                "Alpha",
                "1",
                vec![member("1", Role::Titulaire), member("2", Role::Titulaire), member("4", Role::Remplacant)],
            )
        }
    }

    fn board(teams: Vec<Team>, reserve: &[&str]) -> CycleBoard {
        CycleBoard {
            cycle: CycleView::new("c1", "EU-0 1810", Some("Rouge Désert")),
            teams,
            reserve: reserve.iter().map(|u| (*u).to_owned()).collect(),
        }
    }

    fn slots() -> HashMap<String, String> {
        HashMap::from([("2".to_owned(), "21 h - 1 h".to_owned())])
    }

    /// Identifiants des composants interactifs, imbriqués compris.
    fn custom_ids(components: &[Component]) -> Vec<String> {
        components
            .iter()
            .flat_map(|component| match component {
                Component::Container(c) => custom_ids(&c.components),
                Component::ActionRow(r) => custom_ids(&r.components),
                Component::Button(b) => b.custom_id.clone().into_iter().collect(),
                Component::SelectMenu(s) => vec![s.custom_id.clone()],
                _ => Vec::new(),
            })
            .collect()
    }

    fn options(components: &[Component], custom_id: &str) -> Vec<SelectMenuOption> {
        components
            .iter()
            .flat_map(|component| match component {
                Component::ActionRow(r) => options(&r.components, custom_id),
                Component::SelectMenu(s) if s.custom_id == custom_id => s.options.clone().unwrap_or_default(),
                _ => Vec::new(),
            })
            .collect()
    }

    fn select_values(components: &[Component], custom_id: &str) -> Vec<String> {
        options(components, custom_id).into_iter().map(|o| o.value).collect()
    }

    fn option_labels(components: &[Component], custom_id: &str) -> Vec<String> {
        options(components, custom_id).into_iter().map(|o| o.label).collect()
    }

    #[test]
    fn the_panel_shows_each_team_with_its_people_and_slots() {
        let panel = panel(&[board(vec![alpha()], &["7"])], &slots());
        let text = v2_text(&panel);
        assert!(text.contains("### 🗺️ EU-0 1810 · Rouge Désert"));
        assert!(text.contains("**Alpha** `#FF8800` · capitaine <@1>"));
        assert!(text.contains("Titulaires 2/3 : <@1>, <@2> (21 h - 1 h)"));
        assert!(text.contains("Remplaçants : <@4>"));
        assert!(text.contains("**Réserve** : <@7>"));
        assert_eq!(
            custom_ids(&panel),
            ["join", "leave", "create", "mine", "reserve", "slot", "staff"].map(|a| format!("equipe:{a}:panel"))
        );
    }

    #[test]
    fn without_a_running_cycle_the_panel_says_so() {
        let text = v2_text(&panel(&[], &HashMap::new()));
        assert!(text.contains("Aucun cycle en cours"));
        let empty = v2_text(&panel(&[board(vec![], &[])], &HashMap::new()));
        assert!(empty.contains("Aucune équipe pour l'instant"));
        assert!(empty.contains("**Réserve** : personne"));
    }

    #[test]
    fn the_panel_stays_within_discord_limits() {
        // Trois cycles chargés : 30 équipes pleines chacune, une réserve de 80 membres.
        let many: Vec<Team> = (0..30)
            .map(|i| {
                let members = (0..6)
                    .map(|j| {
                        member(
                            &format!("{}", 100_000_000_000_000_000u64 + i * 10 + j),
                            if j < 3 { Role::Titulaire } else { Role::Remplacant },
                        )
                    })
                    .collect();
                team(&format!("t{i}"), &format!("Équipe numéro {i}"), "1", members)
            })
            .collect();
        let reserve: Vec<String> = (0..80).map(|i| format!("{}", 200_000_000_000_000_000u64 + i)).collect();
        let reserve: Vec<&str> = reserve.iter().map(String::as_str).collect();
        let boards = [board(many.clone(), &reserve), board(many.clone(), &reserve), board(many, &reserve)];
        let panel = panel(&boards, &HashMap::new());
        let (text, count) = v2_usage(&panel);
        assert!(text <= V2_TEXT_LIMIT, "{text} octets");
        assert!(count <= V2_COMPONENT_LIMIT, "{count} composants");
        assert!(v2_text(&panel).contains("autres équipes (voir le site)"));
    }

    #[test]
    fn joining_offers_open_seats_and_substitute_places() {
        let full = team(
            "t2",
            "Bravo",
            "5",
            vec![member("5", Role::Titulaire), member("6", Role::Titulaire), member("8", Role::Titulaire)],
        );
        let menu = join_menu(&[board(vec![alpha(), full], &[])], "9");
        assert_eq!(select_values(&menu.components, "equipe:join-t:pick"), ["t1"]);
        assert_eq!(select_values(&menu.components, "equipe:join-r:pick"), ["t1", "t2"]);
        // Déjà remplaçant d'Alpha : il peut y passer titulaire, pas y redevenir remplaçant.
        let sub = join_menu(&[board(vec![alpha()], &[])], "4");
        assert_eq!(select_values(&sub.components, "equipe:join-t:pick"), ["t1"]);
        assert!(select_values(&sub.components, "equipe:join-r:pick").is_empty());
        assert!(join_menu(&[board(vec![], &[])], "9").content.contains("Aucune équipe"));
    }

    #[test]
    fn my_team_lists_the_members_and_captain_actions() {
        let team = alpha();
        let cycle = CycleView::new("c1", "EU-0 1810", None);
        let mine = [Listed { cycle: &cycle, team: &team }];
        let captain = my_teams(&mine, "1", &slots(), &HashMap::new());
        assert!(captain.content.contains("**Alpha**"));
        assert!(captain.content.contains("Tu es capitaine"));
        assert_eq!(custom_ids(&captain.components), ["equipe:edit:t1", "equipe:captain:pick", "equipe:remove:pick"]);
        // Le capitaine ne se nomme pas lui-même et ne se retire pas : il quitte.
        assert_eq!(select_values(&captain.components, "equipe:captain:pick"), ["t1:2", "t1:4"]);
        assert_eq!(select_values(&captain.components, "equipe:remove:pick"), ["t1:2", "t1:4"]);

        let plain = my_teams(&mine, "2", &slots(), &HashMap::new());
        assert!(plain.components.is_empty());
        assert!(!plain.content.contains("Tu es capitaine"));
        assert!(my_teams(&[], "2", &slots(), &HashMap::new()).content.contains("aucune équipe"));
    }

    #[test]
    fn the_staff_menu_manages_every_team() {
        let names = HashMap::from([("2".to_owned(), "Bob".to_owned())]);
        let menu = staff_menu(&[board(vec![alpha()], &[])], &["c1".to_owned()], &names);
        assert!(option_labels(&menu.components, "equipe:remove:pick").contains(&"Bob (titulaire)".to_owned()));
        assert_eq!(
            custom_ids(&menu.components),
            [
                "equipe:autofill:all",
                "equipe:renew:c1",
                "equipe:delete:pick",
                "equipe:captain:pick",
                "equipe:remove:pick"
            ]
        );
        assert!(menu.content.contains("Reconduire"));
        assert_eq!(select_values(&menu.components, "equipe:remove:pick"), ["t1:1", "t1:2", "t1:4"]);
        // Aucun cycle avant celui-ci : pas de bouton de reconduction.
        let first = staff_menu(&[board(vec![alpha()], &[])], &[], &HashMap::new());
        assert!(!custom_ids(&first.components).contains(&"equipe:renew:c1".to_owned()));
        assert!(staff_menu(&[], &[], &HashMap::new()).components.is_empty());
    }

    #[test]
    fn colours_are_read_and_written_in_hex() {
        assert_eq!(parse_color(" #ff8800 "), Ok(Some(0xFF8800)));
        assert_eq!(parse_color("00AA11"), Ok(Some(0x00AA11)));
        assert_eq!(parse_color(""), Ok(None));
        assert!(parse_color("rouge").is_err());
        assert!(parse_color("#12345").is_err());
        assert_eq!(color_hex(0x00AA11), "#00AA11");
    }
}
