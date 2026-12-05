//! Rendu de la recherche de mates, sans Discord ni base : message de chaque
//! recherche et panneau (Components V2), formulaires, appels, journal.

use super::{ACTIVITIES, Activity, GROUP_MAX, GROUP_MIN, NOTE_MAX, expires_at, service::Search};
use crate::{
    discord::components::{
        self, ButtonExt as _, container, label, row, select_option, separator, string_select, text_display, text_input,
    },
    util::{
        format::{TEXT_DISPLAY_LIMIT, bounded_lines, truncate},
        ids::encode_custom_id,
    },
};
use twilight_model::channel::message::{
    Component,
    component::{ButtonStyle, TextInputStyle},
};

pub const NAMESPACE: &str = "mates";
/// Personnes mentionnées par message d'appel : sous les 2 000 caractères et les
/// 100 mentions autorisées de Discord.
pub const MENTION_BATCH: usize = 50;
const OPEN_COLOR: u32 = 0x3b_a5_5d;
const FORMED_COLOR: u32 = 0x58_65_f2;
const CLOSED_COLOR: u32 = 0x86_8e_96;
const PANEL_COLOR: u32 = 0x3b_a5_5d;

/// `custom_id` d'un composant de la recherche de mates.
pub fn cid(action: &str, id: &str) -> String {
    encode_custom_id(NAMESPACE, action, id, None)
}

/// « 💰 Braquage ».
pub fn search_title(search: &Search) -> String {
    Activity::title_of(&search.activity)
}

fn mentions(users: &[String], separator: &str) -> String {
    users.iter().map(|user| format!("<@{user}>")).collect::<Vec<_>>().join(separator)
}

/// Message d'une recherche : activité, places, membres, vocal, boutons.
pub fn search_message(search: &Search, members: &[String]) -> Vec<Component> {
    let created = search.created_at.unix();
    let mut head = format!("## {} — {}/{}", search_title(search), members.len(), search.size);
    if let Some(note) = &search.note {
        head.push_str(&format!("\n📝 {note}"));
    }
    head.push_str(&format!("\nLancée par <@{}> <t:{created}:R>", search.host_id));
    let state = match (search.is_open(), search.filled_at) {
        (true, None) => {
            let left = usize::try_from(search.size).unwrap_or(0).saturating_sub(members.len());
            let places = if left > 1 { format!("{left} places") } else { format!("{left} place") };
            format!("🔎 Encore {places} · fin de la recherche <t:{}:R>", expires_at(search.created_at).unix())
        }
        (true, Some(_)) => match &search.voice_channel_id {
            Some(voice) => format!("✅ **Groupe complet** · vocal : <#{voice}>"),
            None => "✅ **Groupe complet** : retrouvez-vous en jeu.".to_owned(),
        },
        (false, _) if search.closed_by.is_some() => "🏁 Recherche close.".to_owned(),
        (false, Some(_)) => "🏁 Groupe formé, retiré du tableau.".to_owned(),
        (false, None) => "⌛ Close d'office : personne n'est venu à temps.".to_owned(),
    };
    let color = match (search.is_open(), search.filled_at) {
        (true, None) => OPEN_COLOR,
        (true, Some(_)) => FORMED_COLOR,
        (false, _) => CLOSED_COLOR,
    };
    let mut inner = vec![
        text_display(truncate(&head, TEXT_DISPLAY_LIMIT)),
        separator(),
        text_display(truncate(&format!("👥 {}\n{state}", mentions(members, ", ")), TEXT_DISPLAY_LIMIT)),
    ];
    let button = |action: &str, label: &str, style, emoji: &str| {
        Component::Button(components::button(cid(action, &search.id), label, style).with_emoji(emoji))
    };
    if search.is_searching() {
        inner.push(row(vec![
            button("join", "Rejoindre", ButtonStyle::Success, "🙋"),
            button("leave", "Quitter", ButtonStyle::Secondary, "🚪"),
            button("close", "Clore", ButtonStyle::Secondary, "🏁"),
        ]));
    } else if search.is_open() {
        inner.push(row(vec![button("close", "Clore", ButtonStyle::Secondary, "🏁")]));
    }
    vec![container(Some(color), inner)]
}

/// Appel des abonnés à l'activité d'une nouvelle recherche.
pub fn subscribers_call(search: &Search, users: &[String], link: Option<&str>) -> String {
    let mut text = format!(
        "🎮 {} : <@{}> cherche des mates pour **{}** ({} joueurs).",
        mentions(users, " "),
        search.host_id,
        search_title(search),
        search.size
    );
    if let Some(link) = link {
        text.push_str(&format!("\n{link}"));
    }
    text
}

/// Message privé d'un abonné qui préfère être prévenu ainsi (notifications
/// personnelles) : la recherche et le lien vers son message.
pub fn subscriber_dm(search: &Search, link: Option<&str>) -> String {
    let mut text = format!(
        "🎮 <@{}> cherche des mates pour **{}** ({} joueurs), une activité que tu suis.",
        search.host_id,
        search_title(search),
        search.size
    );
    if let Some(link) = link {
        text.push_str(&format!("\n{link}"));
    }
    text
}

/// Appel du groupe quand il est complet.
pub fn formed_call(search: &Search, members: &[String], voice: Option<&str>) -> String {
    let mut text = format!("✅ {} : groupe complet pour **{}** !", mentions(members, " "), search_title(search));
    if let Some(voice) = voice {
        text.push_str(&format!(" Vocal : <#{voice}>."));
    }
    text
}

/// Une recherche sur le panneau.
pub struct Listed<'a> {
    pub search: &'a Search,
    pub members: usize,
    pub link: Option<String>,
}

/// Panneau du salon : recherches en cours, boutons.
pub fn panel(listed: &[Listed<'_>]) -> Vec<Component> {
    let mut inner = vec![text_display(
        "## 🎮 Recherche de mates\nPersonne avec qui jouer ? « Chercher des mates » publie ta recherche et appelle \
         les abonnés de l'activité ; un vocal s'ouvre quand le groupe est complet. « Mes abonnements » : être \
         appelé ou non, activité par activité.",
    )];
    inner.push(separator());
    let lines: Vec<String> = listed
        .iter()
        .map(|entry| {
            let title = search_title(entry.search);
            let title = match &entry.link {
                Some(link) => format!("[{title}]({link})"),
                None => title,
            };
            let state = if entry.search.filled_at.is_some() { " · complet" } else { "" };
            format!(
                "{title} — <@{}> · {}/{}{state} · <t:{}:R>",
                entry.search.host_id,
                entry.members,
                entry.search.size,
                entry.search.created_at.unix()
            )
        })
        .collect();
    inner.push(text_display(if lines.is_empty() {
        "Aucune recherche en cours.".to_owned()
    } else {
        bounded_lines(&lines, TEXT_DISPLAY_LIMIT, |n| format!("… et {n} autre(s)"))
    }));
    inner.push(separator());
    inner.push(row(vec![
        Component::Button(
            components::button(cid("new", "panel"), "Chercher des mates", ButtonStyle::Success).with_emoji("🎮"),
        ),
        Component::Button(
            components::button(cid("subs", "panel"), "Mes abonnements", ButtonStyle::Secondary).with_emoji("🔔"),
        ),
    ]));
    vec![container(Some(PANEL_COLOR), inner)]
}

fn activity_options() -> Vec<twilight_model::channel::message::component::SelectMenuOption> {
    ACTIVITIES
        .iter()
        .map(|activity| {
            let mut option = select_option(activity.label, activity.code);
            option.emoji = Some(components::emoji(activity.emoji));
            option
        })
        .collect()
}

/// Champs du formulaire « Chercher des mates » : activité, taille, précision.
pub fn launch_fields() -> Vec<Component> {
    let sizes = (GROUP_MIN..=GROUP_MAX).map(|n| select_option(format!("{n} joueurs"), n.to_string())).collect();
    let mut note = text_input("note", TextInputStyle::Short);
    note.placeholder = Some("Banque, ramenez des perceuses…".to_owned());
    note.max_length = Some(NOTE_MAX as u16);
    note.required = Some(false);
    vec![
        label(
            "Activité",
            None,
            Component::SelectMenu(string_select("activite".to_owned(), "Activité", activity_options())),
        ),
        label(
            "Joueurs",
            Some("Toi compris ; sans choix : la taille habituelle de l'activité"),
            Component::SelectMenu({
                let mut menu = string_select("taille".to_owned(), "Taille du groupe", sizes);
                menu.required = Some(false);
                menu
            }),
        ),
        label("Précision", Some("Facultatif"), Component::TextInput(note)),
    ]
}

/// Menu des abonnements, pré-coché avec ceux de la personne.
pub fn subscriptions_menu(current: &[String]) -> Vec<Component> {
    let options = activity_options()
        .into_iter()
        .map(|mut option| {
            option.default = current.contains(&option.value);
            option
        })
        .collect::<Vec<_>>();
    let mut menu = string_select(cid("subs-set", "panel"), "Aucune activité", options);
    menu.min_values = Some(0);
    menu.max_values = Some(u8::try_from(ACTIVITIES.len()).unwrap_or(25));
    vec![row(vec![Component::SelectMenu(menu)])]
}

/// Libellé d'une recherche hors Markdown (autocomplétion).
pub fn search_label(search: &Search, members: usize) -> String {
    let at = search.created_at.paris().strftime("%H:%M");
    format!("{} · {}/{} · lancée à {at}", search_title(search), members, search.size)
}

/// Détail du journal pour une recherche lancée.
pub fn journal_launched(search: &Search) -> String {
    let mut details = format!("**{}** · {} joueurs", search_title(search), search.size);
    if let Some(note) = &search.note {
        details.push_str(&format!(" · {note}"));
    }
    details
}

/// Détail du journal pour une recherche close.
pub fn journal_closed(search: &Search) -> String {
    format!("**{}** lancée par <@{}>", search_title(search), search.host_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discord::components::{v2_text, v2_usage};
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

    fn people(list: &[&str]) -> Vec<String> {
        list.iter().map(|u| (*u).to_owned()).collect()
    }

    #[test]
    fn an_open_search_shows_its_activity_its_places_and_how_to_join() {
        let search = Search::sample("s1", at(20, 0));
        let members = people(&["host", "u2"]);
        let message = search_message(&search, &members);
        let text = v2_text(&message);
        assert!(text.contains("💰 Braquage") && text.contains("2/3"), "{text}");
        assert!(text.contains("banque"), "{text}");
        assert!(text.contains(&format!("<@host> <t:{}:R>", at(20, 0).unix())), "{text}");
        assert!(text.contains("<@host>, <@u2>") && text.contains("1 place"), "{text}");
        assert!(text.contains(&format!("<t:{}:R>", at(21, 0).unix())), "fin de la recherche : {text}");
        assert_eq!(buttons(&message), ["Clore", "Quitter", "Rejoindre"]);
        let (length, count) = v2_usage(&message);
        assert!(count <= V2_COMPONENT_LIMIT && length <= V2_TEXT_LIMIT);
    }

    #[test]
    fn a_formed_group_gives_its_voice_and_a_closed_search_has_no_button() {
        let mut search = Search::sample("s1", at(20, 0));
        search.filled_at = Some(at(20, 5));
        search.voice_channel_id = Some("555".to_owned());
        let members = people(&["host", "u2", "u3"]);
        let message = search_message(&search, &members);
        let text = v2_text(&message);
        assert!(text.contains("Groupe complet") && text.contains("<#555>"), "{text}");
        assert_eq!(buttons(&message), ["Clore"]);
        search.closed_at = Some(at(21, 0));
        assert!(buttons(&search_message(&search, &members)).is_empty());
        search.filled_at = None;
        assert!(v2_text(&search_message(&search, &members)).contains("Close d'office"));
    }

    #[test]
    fn calls_mention_the_subscribers_and_the_formed_group() {
        let search = Search::sample("s1", at(20, 0));
        let call = subscribers_call(&search, &people(&["u7", "u8"]), Some("https://x/1"));
        assert!(call.starts_with("🎮 <@u7> <@u8>") && call.contains("Braquage") && call.ends_with("https://x/1"));
        let formed = formed_call(&search, &people(&["host", "u2", "u3"]), Some("555"));
        assert!(formed.contains("<@host> <@u2> <@u3>") && formed.contains("<#555>"), "{formed}");
        assert!(!formed_call(&search, &people(&["host"]), None).contains("<#"));
    }

    #[test]
    fn a_subscriber_who_prefers_a_private_message_gets_the_search_and_its_link() {
        let search = Search::sample("s1", at(20, 0));
        let dm = subscriber_dm(&search, Some("https://x/1"));
        assert!(dm.starts_with("🎮 <@host> cherche des mates pour **💰 Braquage"), "{dm}");
        assert!(dm.contains("3 joueurs") && dm.contains("activité que tu suis") && dm.ends_with("https://x/1"), "{dm}");
        assert!(!subscriber_dm(&search, None).contains("https://"));
    }

    #[test]
    fn a_batch_of_calls_fits_in_one_discord_message() {
        let search = Search::sample("s1", at(20, 0));
        let batch: Vec<String> = (0..MENTION_BATCH).map(|n| format!("{n:020}")).collect();
        let link = "https://discord.com/channels/12345678901234567890/12345678901234567890/12345678901234567890";
        assert!(subscribers_call(&search, &batch, Some(link)).chars().count() <= 2000);
        assert!(formed_call(&search, &batch[..3], Some("12345678901234567890")).chars().count() <= 2000);
    }

    #[test]
    fn the_panel_lists_the_searches_with_its_two_buttons() {
        let search = Search::sample("s1", at(20, 0));
        let listed = [Listed { search: &search, members: 2, link: Some("https://x/1".to_owned()) }];
        let message = panel(&listed);
        let text = v2_text(&message);
        assert!(text.contains("[💰 Braquage](https://x/1)") && text.contains("2/3"), "{text}");
        assert_eq!(buttons(&message), ["Chercher des mates", "Mes abonnements"]);
        assert!(v2_text(&panel(&[])).contains("Aucune recherche en cours"));
    }

    #[test]
    fn journal_entries_name_the_activity() {
        let mut search = Search::sample("s1", at(20, 0));
        assert_eq!(journal_launched(&search), "**💰 Braquage** · 3 joueurs · banque");
        search.closed_by = Some("u9".to_owned());
        assert_eq!(journal_closed(&search), "**💰 Braquage** lancée par <@host>");
    }
}
