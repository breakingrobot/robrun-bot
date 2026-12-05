//! Rendu des ops, sans Discord ni base : message de chaque op et panneau
//! (Components V2), menus et réponses éphémères.

use super::{
    Kind, Outcome, Phase, Publication, Status,
    compose::Composition,
    current_phase, phases,
    service::{Absence, Op, Response},
};
use crate::{
    discord::components::{
        self, ButtonExt as _, container, row, select_option, separator, string_select, text_display,
    },
    util::{
        format::{TEXT_DISPLAY_LIMIT, bounded_lines, mention, truncate},
        ids::encode_custom_id,
        time::DbTime,
    },
};
use twilight_model::channel::message::{Component, component::ButtonStyle};

pub const NAMESPACE: &str = "op";
const PANEL_COLOR: u32 = 0x9c_36_b5;
/// Ops listées sur le panneau, des plus proches aux plus lointaines.
const PANEL_OPS: usize = 15;

/// `custom_id` d'un composant des ops.
pub fn cid(action: &str, id: &str) -> String {
    encode_custom_id(NAMESPACE, action, id, None)
}

/// `custom_id` d'un composant qui porte une valeur (réponse, type d'op).
pub fn cid_with(action: &str, id: &str, payload: &str) -> String {
    encode_custom_id(NAMESPACE, action, id, Some(payload))
}

fn kind_color(kind: Kind) -> u32 {
    match kind {
        Kind::Commerce => 0xf0_8c_00,
        Kind::District => 0x1c_7e_d6,
        Kind::Braquage => 0x2f_9e_44,
        Kind::Raid => 0xe0_31_31,
        Kind::Defense => 0x84_5e_f7,
    }
}

/// « 🏪 Conflit de commerce · Port Nord » (le titre n'est répété que s'il
/// apporte quelque chose).
pub fn op_title(op: &Op) -> String {
    let kind = op.kind();
    if op.title.trim().is_empty() || op.title.trim() == kind.label() {
        format!("{} {}", kind.emoji(), kind.label())
    } else {
        format!("{} {} · {}", kind.emoji(), kind.label(), op.title.trim())
    }
}

/// Effectif lisible : `6v6` pour un conflit, `9 joueurs` ailleurs.
pub fn size_label(kind: Kind, size: Option<u8>) -> Option<String> {
    let size = size?;
    Some(if kind.is_conflict() { format!("{size}v{size}") } else { format!("{size} joueurs") })
}

/// Lignes d'horaire : début (ou combat) et phases d'un conflit.
fn schedule_lines(op: &Op, now: DbTime) -> Vec<String> {
    let kind = op.kind();
    let at = op.starts_at.unix();
    let size = size_label(kind, op.size).map(|s| format!(" · {s}")).unwrap_or_default();
    let mut lines = vec![if kind.is_conflict() {
        format!("⚔️ Combat <t:{at}:F> (<t:{at}:R>){size}")
    } else {
        format!("🕒 Début <t:{at}:F> (<t:{at}:R>){size}")
    }];
    let phases = phases(kind, op.starts_at);
    if !phases.is_empty() {
        let current = op.is_open().then(|| current_phase(&phases, now)).flatten();
        lines.push(
            phases.iter().map(|phase| phase_label(kind, phase, current.as_ref())).collect::<Vec<_>>().join(" · "),
        );
    }
    lines
}

fn phase_label(kind: Kind, phase: &Phase, current: Option<&Phase>) -> String {
    let text = format!("{} <t:{}:t>–<t:{}:t>", phase.kind.label(kind), phase.starts.unix(), phase.ends.unix());
    if current.is_some_and(|c| c.kind == phase.kind) { format!("▶ **{text}**") } else { text }
}

/// Décompte des réponses : « ✅ Présent 4 · ⏰ Retard 1 · ❌ Absent 2 ».
pub fn counts(responses: &[Response]) -> String {
    Status::ALL
        .iter()
        .map(|status| {
            let n = responses.iter().filter(|r| r.status == *status).count();
            format!("{} {} {n}", status.emoji(), status.label())
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Une réponse : son emoji et la mention.
fn answer(user: &str, status: Option<Status>) -> String {
    format!("{} {}", status.map_or("▫️", Status::emoji), mention(user))
}

fn mentions(users: &[String]) -> String {
    users.iter().map(mention).collect::<Vec<_>>().join(" ")
}

/// Composition par équipe (avec cycle) ou liste par réponse (sans cycle).
fn composition_text(responses: &[Response], composition: Option<&Composition>, budget: usize) -> String {
    let Some(composition) = composition else {
        let lines: Vec<String> = Status::ALL
            .iter()
            .filter_map(|status| {
                let users: Vec<String> =
                    responses.iter().filter(|r| r.status == *status).map(|r| r.user_id.clone()).collect();
                (!users.is_empty()).then(|| format!("{} **{}** : {}", status.emoji(), status.label(), mentions(&users)))
            })
            .collect();
        if lines.is_empty() {
            return "Personne n'a encore répondu.".to_owned();
        }
        return bounded_lines(&lines, budget, |n| format!("… et {n} ligne(s) de plus sur le site"));
    };
    let mut header = format!("**Composition** · trios complets {}", composition.complete_trios());
    if let Some(needed) = composition.needed_trios {
        header.push_str(&format!(" / {needed}"));
    }
    let mut lines = vec![header];
    for team in &composition.teams {
        if team.absent() {
            lines.push(format!("**{}** — personne ne vient", team.name));
            continue;
        }
        let mut line = format!(
            "**{}** {}",
            team.name,
            team.titulaires.iter().map(|(user, status)| answer(user, *status)).collect::<Vec<_>>().join(" ")
        );
        if !team.fill.is_empty() {
            line.push_str(&format!(" · remplaçant(s) {}", mentions(&team.fill)));
        }
        if team.missing > 0 {
            line.push_str(&format!(" · **{} place(s) libre(s)**", team.missing));
            if !team.suggested.is_empty() {
                line.push_str(&format!(" → proposé(s) : {}", mentions(&team.suggested)));
            }
        }
        lines.push(line);
    }
    if !composition.free.is_empty() {
        lines.push(format!("Sans équipe : {}", mentions(&composition.free)));
    }
    bounded_lines(&lines, budget, |n| format!("… et {n} ligne(s) de plus sur le site"))
}

/// Ce qu'il faut pour afficher une op.
pub struct OpCard<'a> {
    pub op: &'a Op,
    pub responses: &'a [Response],
    pub composition: Option<&'a Composition>,
    /// Serveur de jeu du cycle de l'op.
    pub cycle_label: Option<&'a str>,
    pub now: DbTime,
}

/// Message d'une op : horaire, phases, réponses, composition et boutons.
pub fn op_message(card: &OpCard<'_>) -> Vec<Component> {
    let op = card.op;
    let mut head = format!("## {}", op_title(op));
    for line in schedule_lines(op, card.now) {
        head.push('\n');
        head.push_str(&line);
    }
    if let Some(cycle) = card.cycle_label {
        head.push_str(&format!("\n🎮 {cycle}"));
    }
    if let Some(voice) = &op.voice_channel_id {
        head.push_str(&format!("\n🔊 Vocal d'op : <#{voice}>"));
    }
    if let Some(outcome) = op.outcome() {
        head.push_str(&format!("\n\n**{} {}**", outcome.emoji(), outcome.label()));
        if let Some(note) = op.result_note.as_deref().filter(|n| !n.trim().is_empty()) {
            head.push_str(&format!(" — {}", note.trim()));
        }
    }
    let mut inner = vec![text_display(truncate(&head, TEXT_DISPLAY_LIMIT)), separator()];
    inner.push(text_display(counts(card.responses)));
    inner.push(text_display(composition_text(card.responses, card.composition, TEXT_DISPLAY_LIMIT)));
    if op.is_open() {
        inner.push(separator());
        inner.extend(op_buttons(&op.id));
    }
    vec![container(Some(kind_color(op.kind())), inner)]
}

fn op_buttons(op_id: &str) -> Vec<Component> {
    let answer = |status: Status, style| {
        Component::Button(
            components::button(cid_with("rsvp", op_id, status.code()), status.label(), style)
                .with_emoji(status.emoji()),
        )
    };
    let staff = |action: &str, label: &str, emoji: &str| {
        Component::Button(components::button(cid(action, op_id), label, ButtonStyle::Secondary).with_emoji(emoji))
    };
    vec![row(vec![
        answer(Status::Present, ButtonStyle::Success),
        answer(Status::Retard, ButtonStyle::Primary),
        answer(Status::Absent, ButtonStyle::Danger),
        staff("close", "Clore", "🏁"),
        staff("cancel", "Annuler", "🚫"),
    ])]
}

/// Détail du journal pour une op créée (Discord et site).
pub fn journal_created(op: &Op) -> String {
    format!("**{}** · <t:{}:f>", op_title(op), op.starts_at.unix())
}

/// Détail du journal pour une op close ou annulée (Discord et site).
pub fn journal_closed(op: &Op, outcome: Outcome) -> String {
    let mut details = format!("**{}** · {} {}", op_title(op), outcome.emoji(), outcome.label());
    if let Some(note) = &op.result_note {
        details.push_str(&format!(" — {note}"));
    }
    details
}

/// Fin du message de création : lien vers l'op, ou ce qu'il faut faire pour qu'elle paraisse sur Discord.
pub fn publication_note(publication: Publication, link: Option<&str>) -> String {
    match publication {
        Publication::Done => link.map(|link| format!("\n{link}")).unwrap_or_default(),
        Publication::NoChannel => {
            "\nAucun salon des ops n'est réglé : elle n'est visible que sur le site. Un admin le \
                                   règle avec `/config ops salon:#…`."
                .to_owned()
        }
        Publication::Failed => "\nLe bot n'a pas pu la publier dans le salon des ops : elle n'est visible que sur le \
                                site. Un admin vérifie le salon et les droits du bot avec `/config etat`."
            .to_owned(),
    }
}

/// Lien vers le message d'une op publiée.
pub fn message_link(guild: &str, channel: &str, message: &str) -> String {
    format!("https://discord.com/channels/{guild}/{channel}/{message}")
}

/// Une op ouverte sur le panneau, avec son lien.
pub struct Listed<'a> {
    pub op: &'a Op,
    pub responses: &'a [Response],
    pub link: Option<String>,
}

/// Panneau des ops : ops ouvertes et boutons « Nouvelle op », « Mes absences ».
pub fn panel(ops: &[Listed<'_>]) -> Vec<Component> {
    let mut inner = vec![text_display(
        "## 📅 Ops du clan\nRéponds Présent, Retard ou Absent sur le message de chaque op. Absent plusieurs jours ? \
         Déclare-le une fois dans « Mes absences ».",
    )];
    inner.push(separator());
    let lines: Vec<String> = ops
        .iter()
        .take(PANEL_OPS)
        .map(|entry| {
            let at = entry.op.starts_at.unix();
            let coming = entry.responses.iter().filter(|r| r.status.coming()).count();
            let title = match &entry.link {
                Some(link) => format!("[{}]({link})", op_title(entry.op)),
                None => op_title(entry.op),
            };
            format!("{title} — <t:{at}:f> (<t:{at}:R>) · {coming} viennent")
        })
        .collect();
    let body = if lines.is_empty() {
        "Aucune op prévue.".to_owned()
    } else {
        let more = ops.len().saturating_sub(PANEL_OPS);
        let mut text = bounded_lines(&lines, TEXT_DISPLAY_LIMIT - 60, |n| format!("… et {n} autre(s)"));
        if more > 0 {
            text.push_str(&format!("\n… et {more} autre(s) sur le site"));
        }
        text
    };
    inner.push(text_display(body));
    inner.push(separator());
    let button = |action: &str, label: &str, style, emoji: &str| {
        Component::Button(components::button(cid(action, "panel"), label, style).with_emoji(emoji))
    };
    inner.push(row(vec![
        button("new", "Nouvelle op", ButtonStyle::Primary, "➕"),
        button("absences", "Mes absences", ButtonStyle::Secondary, "🗓️"),
    ]));
    vec![container(Some(PANEL_COLOR), inner)]
}

/// Premier clic de « Nouvelle op » : choix du type.
pub fn kind_menu() -> Vec<Component> {
    let options = Kind::ALL
        .iter()
        .map(|kind| {
            let mut option = select_option(kind.label(), kind.code());
            option.emoji = Some(components::emoji(kind.emoji()));
            option
        })
        .collect();
    vec![row(vec![Component::SelectMenu(string_select(cid("kind", "panel"), "Type d'op", options))])]
}

/// Absences du membre, avec de quoi en retirer une ou en déclarer une autre.
pub fn absences(list: &[Absence]) -> (String, Vec<Component>) {
    let day = |d: chrono::NaiveDate| d.format("%d/%m/%Y").to_string();
    let label = |a: &Absence| {
        let period = if a.starts_on == a.ends_on {
            day(a.starts_on)
        } else {
            format!("du {} au {}", day(a.starts_on), day(a.ends_on))
        };
        match a.reason.as_deref().filter(|r| !r.trim().is_empty()) {
            Some(reason) => format!("{period} ({})", reason.trim()),
            None => period,
        }
    };
    let text = if list.is_empty() {
        "🗓️ Aucune absence déclarée. Chaque op d'une absence te compte « Absent » d'office ; tu peux toujours \
         changer ta réponse sur l'op."
            .to_owned()
    } else {
        let lines: Vec<String> = list.iter().map(|a| format!("• {}", label(a))).collect();
        format!("🗓️ **Tes absences**\n{}", lines.join("\n"))
    };
    let mut rows = vec![row(vec![Component::Button(
        components::button(cid("absence-new", "panel"), "Déclarer une absence", ButtonStyle::Primary).with_emoji("➕"),
    )])];
    if !list.is_empty() {
        let options =
            list.iter().take(25).map(|a| select_option(truncate(&label(a), 100), a.id.clone())).collect::<Vec<_>>();
        rows.push(row(vec![Component::SelectMenu(string_select(
            cid("absence-del", "panel"),
            "Retirer une absence",
            options,
        ))]));
    }
    (truncate(&text, crate::util::format::MESSAGE_LIMIT), rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discord::components::{v2_text, v2_usage};
    use crate::modules::equipes::service::{Member, Role, Team};
    use crate::modules::ops::compose::compose;
    use crate::util::format::{V2_COMPONENT_LIMIT, V2_TEXT_LIMIT};
    use chrono::TimeZone as _;
    use std::collections::HashMap;

    fn utc(day: u32, hour: u32, minute: u32) -> DbTime {
        DbTime(chrono::Utc.with_ymd_and_hms(2026, 12, day, hour, minute, 0).unwrap())
    }

    fn op(kind: Kind, title: &str) -> Op {
        Op::sample("op1", kind, title, Some(6), utc(5, 16, 30))
    }

    fn response(user: &str, status: Status) -> Response {
        Response { user_id: user.to_owned(), status, from_absence: false, responded_at: utc(5, 10, 0) }
    }

    #[test]
    fn a_conflict_shows_its_phases_and_marks_the_current_one() {
        let op = op(Kind::Commerce, "Port Nord");
        let card =
            OpCard { op: &op, responses: &[], composition: None, cycle_label: Some("EU-0 1810"), now: utc(5, 16, 0) };
        let text = v2_text(&op_message(&card));
        assert!(text.contains("## 🏪 Conflit de commerce · Port Nord"), "{text}");
        assert!(text.contains(&format!("⚔️ Combat <t:{}:F>", utc(5, 16, 30).unix())), "{text}");
        assert!(text.contains("· 6v6"), "{text}");
        assert!(text.contains(&format!("▶ **Pause <t:{}:t>", utc(5, 15, 30).unix())), "{text}");
        assert!(text.contains("🎮 EU-0 1810"), "{text}");
        assert!(text.contains("Personne n'a encore répondu."), "{text}");
    }

    #[test]
    fn a_free_op_has_no_phase_and_lists_answers_without_a_cycle() {
        let op = op(Kind::Raid, "Raid");
        let responses =
            [response("u1", Status::Present), response("u2", Status::Absent), response("u3", Status::Present)];
        let card = OpCard { op: &op, responses: &responses, composition: None, cycle_label: None, now: utc(5, 10, 0) };
        let text = v2_text(&op_message(&card));
        assert!(text.starts_with("## 💣 Raid\n🕒 Début"), "{text}");
        assert!(!text.contains("Enchères"), "{text}");
        assert!(text.contains("✅ Présent 2 · ⏰ Retard 0 · ❌ Absent 1"), "{text}");
        assert!(text.contains("✅ **Présent** : <@u1> <@u3>"), "{text}");
    }

    #[test]
    fn the_composition_names_missing_places_and_suggestions() {
        let team = Team {
            id: "t1".to_owned(),
            cycle_id: "c1".to_owned(),
            name: "Alpha".to_owned(),
            color: None,
            captain_id: "a1".to_owned(),
            voice_channel_id: None,
            thread_id: None,
            members: ["a1", "a2", "a3"]
                .iter()
                .map(|u| Member { user_id: (*u).to_owned(), role: Role::Titulaire })
                .collect(),
        };
        let responses =
            [response("a1", Status::Present), response("a2", Status::Absent), response("r1", Status::Retard)];
        let map: HashMap<String, Status> = responses.iter().map(|r| (r.user_id.clone(), r.status)).collect();
        let order: Vec<String> = responses.iter().map(|r| r.user_id.clone()).collect();
        let composition = compose(&[team], &["r1".to_owned()], &map, &order, Some(6));
        let op = op(Kind::Commerce, "");
        let card = OpCard {
            op: &op,
            responses: &responses,
            composition: Some(&composition),
            cycle_label: None,
            now: utc(5, 10, 0),
        };
        let text = v2_text(&op_message(&card));
        assert!(text.contains("**Composition** · trios complets 0 / 2"), "{text}");
        assert!(
            text.contains("**Alpha** ✅ <@a1> ❌ <@a2> ▫️ <@a3> · **2 place(s) libre(s)** → proposé(s) : <@r1>"),
            "{text}"
        );
        assert!(text.starts_with("## 🏪 Conflit de commerce\n"), "titre vide : {text}");
    }

    #[test]
    fn a_closed_op_shows_its_outcome_and_loses_its_buttons() {
        let mut op = op(Kind::Braquage, "Banque");
        op.close_for_test(Outcome::Reussie, Some("424 000 $"));
        let card = OpCard { op: &op, responses: &[], composition: None, cycle_label: None, now: utc(5, 18, 0) };
        let components = op_message(&card);
        let text = v2_text(&components);
        assert!(text.contains("**🏆 Réussie** — 424 000 $"), "{text}");
        let open = op_message(&OpCard { op: &super::tests::op(Kind::Braquage, "Banque"), ..card });
        assert!(v2_usage(&components).1 < v2_usage(&open).1, "plus de boutons");
    }

    #[test]
    fn crowded_ops_stay_within_discord_limits() {
        let op = op(Kind::District, "Centre");
        let responses: Vec<Response> =
            (0..150).map(|n| response(&format!("1234567890123456{n:03}"), Status::Present)).collect();
        let card = OpCard {
            op: &op,
            responses: &responses,
            composition: None,
            cycle_label: Some("EU-0 1810"),
            now: utc(5, 9, 0),
        };
        let (text, count) = v2_usage(&op_message(&card));
        assert!(text <= V2_TEXT_LIMIT && count <= V2_COMPONENT_LIMIT, "{text} octets, {count} composants");

        let ops: Vec<Op> =
            (0..30).map(|n| Op::sample(&format!("op{n}"), Kind::Raid, "Raid", None, utc(6, 20, 0))).collect();
        let listed: Vec<Listed<'_>> = ops
            .iter()
            .map(|op| Listed { op, responses: &responses, link: Some(message_link("1", "2", &op.id)) })
            .collect();
        let components = panel(&listed);
        let (text, count) = v2_usage(&components);
        assert!(text <= V2_TEXT_LIMIT && count <= V2_COMPONENT_LIMIT, "{text} octets, {count} composants");
        assert!(v2_text(&components).contains("… et 15 autre(s) sur le site"));
        assert!(v2_text(&panel(&[])).contains("Aucune op prévue."));
    }

    #[test]
    fn custom_ids_fit_discord_limits() {
        let id = crate::util::ids::new_id();
        for raw in [
            cid_with("rsvp", &id, Status::Retard.code()),
            cid("close", &id),
            cid_with("create-modal", "panel", "commerce"),
        ] {
            assert!(raw.len() <= 100, "{raw}");
        }
        assert_eq!(kind_menu().len(), 1);
    }

    #[test]
    fn absences_are_listed_with_a_way_to_remove_them() {
        let day = |n| chrono::NaiveDate::from_ymd_opt(2026, 12, n).unwrap();
        let list = [
            Absence {
                id: "a1".to_owned(),
                user_id: "u1".to_owned(),
                starts_on: day(12),
                ends_on: day(14),
                reason: Some("Vacances".to_owned()),
            },
            Absence {
                id: "a2".to_owned(),
                user_id: "u1".to_owned(),
                starts_on: day(20),
                ends_on: day(20),
                reason: None,
            },
        ];
        let (text, rows) = absences(&list);
        assert!(text.contains("• du 12/12/2026 au 14/12/2026 (Vacances)\n• 20/12/2026"), "{text}");
        assert_eq!(rows.len(), 2);
        let (text, rows) = absences(&[]);
        assert!(text.contains("Aucune absence déclarée"));
        assert_eq!(rows.len(), 1);
    }

    #[test]
    fn the_creation_note_tells_a_missing_channel_from_a_failed_publication() {
        let link = "https://discord.com/channels/1/2/3";
        assert_eq!(publication_note(Publication::Done, Some(link)), format!("\n{link}"));
        assert!(publication_note(Publication::NoChannel, None).contains("/config ops salon:#…"));
        let failed = publication_note(Publication::Failed, None);
        assert!(failed.contains("n'a pas pu la publier"), "{failed}");
        assert!(failed.contains("/config etat"), "{failed}");
        // Publiée, mais lien introuvable : rien à ajouter plutôt qu'un faux diagnostic.
        assert_eq!(publication_note(Publication::Done, None), "");
    }
}
