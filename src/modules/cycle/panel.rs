//! Panneau « Serveur du clan » : serveurs de jeu suivis, compte à rebours
//! avant le wipe, frise J1 à J7 avec les objectifs, équipes du cycle et vote
//! du prochain serveur de jeu. Message permanent en Components V2, édité sur
//! place à chaque changement et chaque minute.

use super::service::{self, Cycle, Tally, WipeSource};
use super::{CYCLE_DAYS, day_of};
use crate::modules::equipes::service as equipes;
use crate::{
    context::Ctx,
    discord::{
        components::{self, ButtonExt as _, container, row, separator, string_select, text_display},
        messages::{self, Outgoing, parse_id},
        site,
    },
    util::{
        format::{and_others, bounded_lines, plural, truncate},
        ids::encode_custom_id,
        time::DbTime,
    },
};
use anyhow::Result;
use sqlx::SqlitePool;
use twilight_model::channel::message::{Component, component::ButtonStyle};

pub const NAMESPACE: &str = "cycle";

/// Crédit exigé par la licence CC BY 4.0 de ROB RUN Status.
pub const CREDIT: &str = "Data: ROB RUN Status (robrunstatus.com)";

/// Couleur de l'encadré.
const ACCENT: u32 = 0xe67e22;
/// Serveurs de jeu détaillés sur le panneau ; les suivants sont résumés.
const CARDS_MAX: usize = 4;
/// Propositions montrées (et proposées au menu, 25 au plus chez Discord).
const PROPOSALS_MAX: usize = 25;
/// Longueur affichée d'un objectif du jour.
pub const GOAL_MAX: usize = 100;

/// `custom_id` d'un composant du panneau.
pub fn custom_id(action: &str) -> String {
    encode_custom_id(NAMESPACE, action, "panel", None)
}

/// Serveur de jeu suivi, avec ses équipes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CycleCard {
    pub cycle: Cycle,
    pub teams: usize,
    /// Équipes à 3 titulaires.
    pub full_teams: usize,
}

/// Tout ce que montre le panneau.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PanelData {
    /// Cycles en cours, le prochain wipe d'abord.
    pub cycles: Vec<CycleCard>,
    pub goals: Vec<(u8, String)>,
    pub tally: Vec<Tally>,
}

/// Nom affiché d'un serveur de jeu : `EU-0 1810 · Burning Peak`.
pub fn server_label(server_id: &str, server_name: Option<&str>) -> String {
    match server_name {
        Some(name) => format!("{server_id} · {name}"),
        None => server_id.to_owned(),
    }
}

/// L'équipe a ses 3 titulaires.
pub fn full_trio(team: &equipes::Team) -> bool {
    let titulaires = team.members.iter().filter(|m| m.role == equipes::Role::Titulaire).count();
    titulaires as i64 >= equipes::TITULAIRES_MAX
}

/// Lit en base ce que montre le panneau.
pub async fn load(db: &SqlitePool, guild: &str) -> Result<PanelData> {
    let mut cycles = Vec::new();
    for cycle in service::active(db, guild).await? {
        let teams = equipes::board(db, guild, &cycle.id).await?;
        let full_teams = teams.iter().filter(|team| full_trio(team)).count();
        cycles.push(CycleCard { cycle, teams: teams.len(), full_teams });
    }
    Ok(PanelData { cycles, goals: service::goals(db, guild).await?, tally: service::tally(db, guild).await? })
}

/// D'où vient le wipe, en clair.
pub fn source_label(source: WipeSource) -> &'static str {
    match source {
        WipeSource::Computed => "ouverture + 7 jours",
        WipeSource::Estimate => "estimation ROB RUN Status",
        WipeSource::Manual => "saisi à la main",
    }
}

fn card(card: &CycleCard, now: DbTime) -> String {
    let cycle = &card.cycle;
    let wipe = cycle.wipe_at.unix();
    let day = match day_of(cycle.opened_at, cycle.wipe_at, now) {
        Some(day) => format!("Jour {day} sur {CYCLE_DAYS}"),
        None if now < cycle.opened_at => format!("Ouvre <t:{}:R>", cycle.opened_at.unix()),
        None => "Wipe en cours".to_owned(),
    };
    let teams = match card.teams {
        0 => "aucune équipe".to_owned(),
        teams => format!(
            "{} trio{} complet{} sur {teams} équipe{}",
            card.full_teams,
            plural(card.full_teams),
            plural(card.full_teams),
            plural(teams)
        ),
    };
    format!(
        "### 🎯 {}\n⏳ Wipe <t:{wipe}:R> · <t:{wipe}:f>\n📅 {day} · 👥 {teams}\n-# Wipe : {}",
        server_label(&cycle.server_id, cycle.server_name.as_deref()),
        source_label(cycle.source())
    )
}

/// Frise J1 à J7 : jours passés, jour en cours et objectifs.
fn timeline(goals: &[(u8, String)], today: Option<u8>) -> String {
    let mut lines = vec!["### 🗓️ Frise du cycle".to_owned()];
    for day in 1..=CYCLE_DAYS as u8 {
        let goal =
            goals.iter().find(|(d, _)| *d == day).map_or_else(|| "—".to_owned(), |(_, text)| truncate(text, GOAL_MAX));
        lines.push(match today {
            Some(today) if day == today => format!("▶️ **J{day} (aujourd'hui) — {goal}**"),
            Some(today) if day < today => format!("✅ ~~J{day}~~ — {goal}"),
            _ => format!("▫️ J{day} — {goal}"),
        });
    }
    lines.join("\n")
}

fn vote(tally: &[Tally]) -> String {
    let header = "### 🗳️ Prochain serveur de jeu";
    if tally.is_empty() {
        return format!("{header}\nAucune proposition pour l'instant : propose un serveur de jeu avec le bouton.");
    }
    let lines: Vec<String> = tally
        .iter()
        .enumerate()
        .map(|(rank, t)| {
            let label = server_label(&t.server_id, t.server_name.as_deref());
            format!("{}. **{label}** — {} voix", rank + 1, t.votes)
        })
        .collect();
    format!("{header}\n{}", bounded_lines(&lines, 900, and_others))
}

/// Composants du panneau, sans le bouton « Ouvrir sur le site ».
pub fn render(data: &PanelData, now: DbTime) -> Vec<Component> {
    let mut inner = vec![text_display("## 🗺️ Serveur du clan")];
    if data.cycles.is_empty() {
        inner.push(text_display(
            "Aucun serveur de jeu déclaré. Un lead le déclare avec le bouton « Déclarer le serveur » ou `/cycle ouvrir`.",
        ));
    }
    for shown in data.cycles.iter().take(CARDS_MAX) {
        inner.push(text_display(card(shown, now)));
    }
    if data.cycles.len() > CARDS_MAX {
        let rest: Vec<String> = data.cycles[CARDS_MAX..]
            .iter()
            .map(|c| {
                let label = server_label(&c.cycle.server_id, c.cycle.server_name.as_deref());
                format!("- {label} : wipe <t:{}:R>", c.cycle.wipe_at.unix())
            })
            .collect();
        inner.push(text_display(bounded_lines(&rest, 600, and_others)));
    }
    inner.push(separator());
    // La frise suit le prochain wipe.
    let today = data.cycles.first().and_then(|c| day_of(c.cycle.opened_at, c.cycle.wipe_at, now));
    inner.push(text_display(timeline(&data.goals, today)));
    inner.push(separator());
    inner.push(text_display(vote(&data.tally)));
    if data.cycles.iter().any(|c| c.cycle.source() == WipeSource::Estimate) {
        inner.push(text_display(format!("-# {CREDIT}")));
    }
    if !data.tally.is_empty() {
        let options = data
            .tally
            .iter()
            .take(PROPOSALS_MAX)
            .map(|t| {
                let mut option = components::select_option(
                    truncate(&server_label(&t.server_id, t.server_name.as_deref()), 100),
                    t.id.clone(),
                );
                option.description = Some(format!("{} voix", t.votes));
                option
            })
            .collect();
        inner.push(row(vec![Component::SelectMenu(string_select(
            custom_id("vote"),
            "Voter pour le prochain serveur de jeu",
            options,
        ))]));
    }
    inner.push(row(vec![
        Component::Button(
            components::button(custom_id("declare"), "Déclarer le serveur", ButtonStyle::Primary).with_emoji("🎯"),
        ),
        Component::Button(
            components::button(custom_id("propose"), "Proposer un serveur", ButtonStyle::Secondary).with_emoji("🗳️"),
        ),
        Component::Button(
            components::button(custom_id("goal"), "Objectif du jour", ButtonStyle::Secondary).with_emoji("🗓️"),
        ),
    ]));
    vec![container(Some(ACCENT), inner)]
}

/// Publie le panneau dans son salon (édité, ou republié s'il a disparu), sauf
/// s'il est identique à `last`. Renvoie le rendu, `None` sans salon configuré.
async fn publish(ctx: &Ctx, guild: &str, last: Option<&str>) -> Result<Option<String>> {
    let config = super::config::get(&ctx.db, guild).await?;
    let Some(channel_id) = config.panel_channel_id.as_deref().and_then(parse_id) else {
        return Ok(None);
    };
    let mut components = render(&load(&ctx.db, guild).await?, DbTime::now());
    site::attach_page(ctx, guild, site::Page::Cycles, &mut components);
    let rendered = serde_json::to_string(&components)?;
    if last == Some(rendered.as_str()) && config.panel_message_id.is_some() {
        return Ok(Some(rendered));
    }
    let known = config.panel_message_id.as_deref().and_then(parse_id);
    if let Some(message_id) = messages::upsert(ctx, channel_id, known, &Outgoing::components_v2(components)).await? {
        super::config::set_panel_message(&ctx.db, guild, &message_id.to_string()).await?;
    }
    Ok(Some(rendered))
}

/// Après un changement : met le panneau à jour et prévient le site, sans
/// faire échouer l'action qui l'appelle.
pub async fn refresh(ctx: &Ctx, guild: &str) {
    ctx.events.publish(guild, crate::events::Topic::Cycles);
    if let Err(error) = publish(ctx, guild, None).await {
        tracing::warn!(%guild, ?error, "panneau du cycle : mise à jour impossible");
    }
}

/// Passage de chaque minute : réédite le panneau seulement si son rendu a
/// changé depuis le dernier passage (jour du cycle, équipes, vote…).
pub async fn sync(ctx: &Ctx, guild: &str, seen: &mut std::collections::HashMap<String, String>) -> Result<()> {
    let last = seen.get(guild).map(String::as_str);
    match publish(ctx, guild, last).await? {
        Some(rendered) => seen.insert(guild.to_owned(), rendered),
        None => seen.remove(guild),
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discord::components::{v2_text, v2_usage};
    use crate::util::format::{V2_COMPONENT_LIMIT, V2_TEXT_LIMIT};
    use chrono::TimeZone as _;

    fn at(day: u32, hour: u32) -> DbTime {
        DbTime(chrono::Utc.with_ymd_and_hms(2026, 12, day, hour, 0, 0).unwrap())
    }

    fn cycle(server_id: &str, source: WipeSource) -> Cycle {
        Cycle::sample(server_id, source, at(1, 17), at(8, 17))
    }

    fn tally(id: &str, server_id: &str, votes: i64) -> Tally {
        Tally { id: id.to_owned(), server_id: server_id.to_owned(), server_name: None, votes }
    }

    fn buttons(components: &[Component]) -> Vec<String> {
        let Component::Container(container) = &components[0] else { panic!("encadré attendu") };
        container
            .components
            .iter()
            .filter_map(|c| match c {
                Component::ActionRow(row) => Some(row.components.iter()),
                _ => None,
            })
            .flatten()
            .filter_map(|c| match c {
                Component::Button(b) => b.custom_id.clone(),
                Component::SelectMenu(s) => Some(s.custom_id.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn an_empty_panel_says_how_to_declare_the_server() {
        let components = render(&PanelData::default(), at(3, 9));
        let text = v2_text(&components);
        assert!(text.contains("Aucun serveur de jeu déclaré"));
        assert!(text.contains("Aucune proposition"));
        assert!(!text.contains(CREDIT));
        // Sans proposition, pas de menu de vote.
        assert_eq!(buttons(&components), ["cycle:declare:panel", "cycle:propose:panel", "cycle:goal:panel"]);
    }

    #[test]
    fn the_panel_counts_down_to_the_wipe_with_the_day_and_teams() {
        let data = PanelData {
            cycles: vec![CycleCard { cycle: cycle("EU-0 1810", WipeSource::Computed), teams: 3, full_teams: 2 }],
            goals: vec![(1, "Base posée".to_owned()), (3, "Premier braquage".to_owned())],
            tally: vec![tally("p1", "EU-0 2000", 3), tally("p2", "EU-0 3000", 1)],
        };
        let components = render(&data, at(3, 18));
        let text = v2_text(&components);
        let wipe = at(8, 17).unix();
        assert!(text.contains("EU-0 1810 · Burning Peak"));
        assert!(text.contains(&format!("<t:{wipe}:R>")), "compte à rebours Discord");
        assert!(text.contains("Jour 3 sur 7"));
        assert!(text.contains("2 trios complets sur 3 équipes"));
        // Frise : jours passés barrés, jour en cours en avant, objectifs.
        assert!(text.contains("✅ ~~J1~~ — Base posée"));
        assert!(text.contains("▶️ **J3 (aujourd'hui) — Premier braquage**"));
        assert!(text.contains("▫️ J7 — —"));
        // Vote : décompte et menu.
        assert!(text.contains("1. **EU-0 2000** — 3 voix\n2. **EU-0 3000** — 1 voix"));
        assert!(!text.contains(CREDIT), "pas de crédit sans estimation");
        assert_eq!(buttons(&components)[0], "cycle:vote:panel");
    }

    #[test]
    fn the_estimate_is_credited() {
        let data = PanelData {
            cycles: vec![CycleCard { cycle: cycle("EU-0 1810", WipeSource::Estimate), teams: 0, full_teams: 0 }],
            ..Default::default()
        };
        let text = v2_text(&render(&data, at(3, 9)));
        assert!(text.contains(CREDIT));
        assert!(text.contains("aucune équipe"));
    }

    #[test]
    fn a_crowded_panel_stays_within_discord_limits() {
        let data = PanelData {
            cycles: (0..10)
                .map(|i| CycleCard {
                    cycle: cycle(&format!("EU-0 {:04}", 1000 + i), WipeSource::Estimate),
                    teams: 40,
                    full_teams: 12,
                })
                .collect(),
            goals: (1..=7).map(|day| (day, "x".repeat(500))).collect(),
            tally: (0..60).map(|i| tally(&format!("p{i}"), &format!("EU-0 {:04}", 2000 + i), 60 - i)).collect(),
        };
        let components = render(&data, at(3, 9));
        let (bytes, count) = v2_usage(&components);
        assert!(bytes <= V2_TEXT_LIMIT, "{bytes} octets");
        assert!(count <= V2_COMPONENT_LIMIT, "{count} composants");
        let Component::Container(container) = &components[0] else { panic!("encadré attendu") };
        let menu = container.components.iter().find_map(|c| match c {
            Component::ActionRow(row) => row.components.iter().find_map(|c| match c {
                Component::SelectMenu(menu) => Some(menu.options.as_ref().map_or(0, Vec::len)),
                _ => None,
            }),
            _ => None,
        });
        assert_eq!(menu, Some(PROPOSALS_MAX));
    }
}
