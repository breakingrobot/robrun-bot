//! `/stats` : classement d'une catégorie (cycle ou tous les temps), fiche d'un
//! membre, déclaration des années de prison du cycle. La page « Classements »
//! du site montre la même chose.

use super::{
    Category, DISCORD_TOP, Figures, Ranked,
    config::{self, Change},
    default_cycle, panel, rank,
    service::{self, Collective, Period, Submission},
};
use crate::{
    discord::{
        droits,
        interaction::{GUILD_ONLY, Ix, MANAGE_GUILD_ONLY, Reply, choice},
        options::Options,
        site,
    },
    modules::{
        audit::{self, Action, Entry},
        cycle::{JAIL_YEARS_MAX, service::Cycle},
        permissions::{self, Perm},
    },
    util::{
        format::{MESSAGE_LIMIT, truncate},
        time::DbTime,
    },
};
use anyhow::Result;
use twilight_model::{
    application::{
        command::{Command, CommandType},
        interaction::InteractionContextType,
    },
    channel::ChannelType,
    guild::Permissions,
    id::{Id, marker::UserMarker},
};
use twilight_util::builder::command::{
    BooleanBuilder, ChannelBuilder, CommandBuilder, IntegerBuilder, StringBuilder, SubCommandBuilder, UserBuilder,
};

/// Cycles lus pour choisir celui montré par défaut.
const CYCLES_READ: i64 = 10;

pub fn definition() -> Command {
    let categories = Category::ALL.iter().map(|c| (c.label().to_owned(), c.code().to_owned()));
    let periods = [("Cycle en cours (ou dernier)", "cycle"), ("Tous les temps", "tout")]
        .map(|(label, code)| (label.to_owned(), code.to_owned()));
    CommandBuilder::new("stats", "Classements du clan, fiche d'un membre, années de prison", CommandType::ChatInput)
        .contexts([InteractionContextType::Guild])
        .option(
            SubCommandBuilder::new("classement", "Classement d'une catégorie, avec les résultats du clan")
                .option(StringBuilder::new("categorie", "Catégorie (défaut : temps de jeu)").choices(categories))
                .option(StringBuilder::new("periode", "Période (défaut : cycle en cours)").choices(periods)),
        )
        .option(
            SubCommandBuilder::new("fiche", "Tes chiffres (ou ceux d'un membre) sur le cycle et de tous les temps")
                .option(UserBuilder::new("membre", "Membre (défaut : toi)")),
        )
        .option(
            SubCommandBuilder::new("prison", "Déclare tes années de prison du cycle (0 efface)")
                .option(
                    IntegerBuilder::new("annees", "Années de prison (0 à 40)")
                        .required(true)
                        .min_value(0)
                        .max_value(i64::from(JAIL_YEARS_MAX)),
                )
                .option(UserBuilder::new("membre", "Staff : corriger la déclaration d'un membre"))
                .option(StringBuilder::new("cycle", "Cycle (s'il y en a plusieurs à déclarer)").autocomplete(true)),
        )
        .build()
}

pub async fn handle(ix: &Ix, options: &Options) -> Result<()> {
    match options.sub() {
        "classement" => {
            let category =
                options.string("categorie").as_deref().and_then(Category::from_code).unwrap_or(Category::TempsDeJeu);
            let all_time = options.string("periode").as_deref() == Some("tout");
            leaderboard(ix, category, all_time).await
        }
        "fiche" => sheet(ix, options.user("membre").unwrap_or_else(|| ix.user_id())).await,
        "prison" => {
            let target = options.user("membre").unwrap_or_else(|| ix.user_id());
            let name = if target == ix.user_id() { ix.username() } else { options.user_name(target) };
            let cycle = options.string("cycle");
            prison(ix, options.integer("annees").unwrap_or_default(), target, &name, cycle.as_deref()).await
        }
        _ => Ok(()),
    }
}

/// Cycles proposés à `/stats prison cycle:` : ceux encore déclarables (le staff : les derniers).
pub async fn autocomplete(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.autocomplete(Vec::new()).await;
    };
    if !permissions::can(ix, Perm::StatsDeclarer).await? {
        return ix.autocomplete(Vec::new()).await;
    }
    let (db, guild) = (&ix.ctx.db, guild_id.to_string());
    let cycles = if permissions::can(ix, Perm::StatsGerer).await? {
        service::cycles(db, &guild, 25).await?
    } else {
        service::declarable(db, &guild, DbTime::now()).await?
    };
    let typed = options.focused.as_ref().map(|(_, value)| value.to_lowercase()).unwrap_or_default();
    let choices = cycles
        .iter()
        .map(|cycle| (service::period_label(Some(cycle)), cycle.id.clone()))
        .filter(|(label, _)| label.to_lowercase().contains(&typed))
        .take(25)
        .map(|(label, id)| choice(&truncate(&label, 100), id))
        .collect();
    ix.autocomplete(choices).await
}

/// Réponse éphémère, en tenant compte d'une réponse différée.
async fn say(ix: &Ix, text: impl Into<String>) -> Result<()> {
    let text = truncate(&text.into(), MESSAGE_LIMIT);
    if ix.answered() { ix.edit(Reply::text(text)).await } else { ix.reply(Reply::ephemeral(text)).await }
}

/// Classement d'une catégorie sur le cycle par défaut ou de tous les temps.
async fn leaderboard(ix: &Ix, category: Category, all_time: bool) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else { return Ok(()) };
    if !permissions::require(ix, Perm::StatsVoir).await? {
        return Ok(());
    }
    let (db, guild, now) = (&ix.ctx.db, guild_id.to_string(), DbTime::now());
    let cycles = service::cycles(db, &guild, CYCLES_READ).await?;
    let cycle = shown_cycle(category, all_time, &cycles);
    let period = cycle.map_or_else(|| Period::all_time(now), |cycle| Period::cycle(cycle, now));
    let figures = service::figures(db, &guild, &period).await?;
    let members = service::clan_of(&ix.ctx, guild_id).await?;
    let board = rank(&figures, &members, category);
    let collective = service::collective(db, &guild, &period).await?;
    let text = board_text(category, &service::period_label(cycle), &board, &ix.user_id().to_string(), &collective);
    let row = site::row_for(&ix.ctx, guild_id, site::Page::Classements);
    ix.reply(Reply::ephemeral(text).with_components(row)).await
}

/// Cycle d'un classement : aucun (tous les temps) sur demande, ou pour une
/// catégorie qui vaut pour tous les temps (titre et résultats du clan
/// suivent) ; sinon le cycle par défaut.
fn shown_cycle(category: Category, all_time: bool, cycles: &[Cycle]) -> Option<&Cycle> {
    if all_time || category.all_time_only() { None } else { default_cycle(cycles) }
}

/// Fiche d'un membre : cycle par défaut et tous les temps.
pub(super) async fn sheet(ix: &Ix, target: Id<UserMarker>) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else { return Ok(()) };
    if !permissions::require(ix, Perm::StatsVoir).await? {
        return Ok(());
    }
    let (db, guild, now) = (&ix.ctx.db, guild_id.to_string(), DbTime::now());
    let user = target.to_string();
    if !service::clan_of(&ix.ctx, guild_id).await?.contains(&user) {
        return say(ix, "Ce membre n'est pas du clan : il n'a pas de fiche.").await;
    }
    let cycles = service::cycles(db, &guild, CYCLES_READ).await?;
    let cycle = default_cycle(&cycles);
    let on_cycle = match cycle {
        Some(cycle) => service::figures(db, &guild, &Period::cycle(cycle, now)).await?.remove(&user),
        None => None,
    };
    let mut ever = service::figures(db, &guild, &Period::all_time(now)).await?.remove(&user).unwrap_or_default();
    // Sa propre fiche : son temps total Steam, même masqué aux autres (comme `/steam profil` et le site).
    if target == ix.user_id()
        && let Some(reading) = crate::modules::steam::playtime::reading(db, &guild, &user).await?
    {
        ever.steam_total = service::steam_total(&reading, true);
    }
    let cycle_part = cycle.map(|cycle| (service::period_label(Some(cycle)), on_cycle.unwrap_or_default()));
    let text = sheet_text(&user, cycle_part.as_ref().map(|(label, figures)| (label.as_str(), figures)), &ever);
    let row = site::row_for(&ix.ctx, guild_id, site::Page::Classements);
    ix.reply(Reply::ephemeral(text).with_components(row)).await
}

/// Déclare (ou corrige, pour le staff) les années de prison du cycle.
pub(super) async fn prison(ix: &Ix, years: i64, target: Id<UserMarker>, name: &str, cycle: Option<&str>) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else { return Ok(()) };
    if !permissions::require(ix, Perm::StatsDeclarer).await? {
        return Ok(());
    }
    let for_other = target != ix.user_id();
    if for_other && !permissions::require(ix, Perm::StatsGerer).await? {
        return Ok(());
    }
    if !permissions::require_member(ix, target, name).await? {
        return Ok(());
    }
    let (db, guild, now) = (&ix.ctx.db, guild_id.to_string(), DbTime::now());
    let manager = permissions::can(ix, Perm::StatsGerer).await?;
    let cycle = match cycle.map(str::trim).filter(|c| !c.is_empty()) {
        // Cycle choisi : `submit` vérifie qu'il est du serveur et encore déclarable.
        Some(id) => match service::cycle(db, &guild, id).await? {
            Some(cycle) => cycle,
            None => return say(ix, service::NO_CYCLE).await,
        },
        None => match service::declarable(db, &guild, now).await?.as_slice() {
            [only] => only.clone(),
            [] if manager => match default_cycle(&service::cycles(db, &guild, CYCLES_READ).await?) {
                // Le staff corrige aussi un cycle clos depuis longtemps : le dernier.
                Some(cycle) => cycle.clone(),
                None => return say(ix, service::NO_DECLARABLE).await,
            },
            [] => return say(ix, service::NO_DECLARABLE).await,
            _ => {
                return say(ix, "Plusieurs cycles sont ouverts à la déclaration : précise lequel (option `cycle`).")
                    .await;
            }
        },
    };
    let (user, me) = (target.to_string(), ix.user_id().to_string());
    let ask = Submission { guild: &guild, cycle_id: &cycle.id, user: &user, years, by: &me, manager };
    let done = match service::submit(db, ask, now).await? {
        Ok(done) => done,
        Err(message) => return say(ix, message).await,
    };
    audit::record(ix, Entry::new(Action::StatsPrison, Some(user.clone()), service::journal_line(&user, &done))).await;
    service::changed(&ix.ctx, &guild);
    let label = service::period_label(Some(&done.cycle));
    let who = if for_other { format!("<@{user}>") } else { "Toi".to_owned() };
    let text = match done.years {
        0 => format!("⛓️ Déclaration effacée ({label})."),
        years => format!("⛓️ {who} : **{}** de prison sur le {}.", Category::Prison.display(years), lowercase(&label)),
    };
    say(ix, text).await
}

/// « Cycle EU-0 … » → « cycle EU-0 … » au milieu d'une phrase.
pub(super) fn lowercase(label: &str) -> String {
    let mut chars = label.chars();
    chars.next().map(|first| first.to_lowercase().chain(chars).collect()).unwrap_or_default()
}

/// `/config stats` : salon du panneau permanent des classements.
pub fn config_subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new("stats", "Stats : panneau des classements")
        .option(ChannelBuilder::new("salon", "Salon du panneau").channel_types([ChannelType::GuildText]))
        .option(BooleanBuilder::new("arreter", "Oui : retire le panneau"))
}

pub async fn config(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    let (db, guild) = (&ix.ctx.db, guild_id.to_string());
    let change = match (options.channel("salon"), options.boolean("arreter").unwrap_or(false)) {
        (Some(_), true) => {
            return say(
                ix,
                "Choisis : `salon:` pour publier le panneau, ou `arreter:true` pour le retirer, pas les deux.",
            )
            .await;
        }
        (Some(channel), false) => Some((channel, Change::Channel(channel.to_string()))),
        (None, true) => None,
        (None, false) => {
            let settings = config::get(db, &guild).await?;
            return say(ix, config_text(&ix.ctx, &settings)).await;
        }
    };
    if !ix.has_permission(Permissions::MANAGE_GUILD) {
        return ix.reply(Reply::ephemeral(MANAGE_GUILD_ONLY)).await;
    }
    let Some((channel_id, change)) = change else {
        let before = config::get(db, &guild).await?;
        config::update(db, &guild, &Change::Stop, DbTime::now()).await?;
        panel::remove(&ix.ctx, before.channel_id.as_deref(), before.panel_message_id.as_deref()).await;
        return say(ix, "Panneau des classements retiré. `/stats` et le site restent là.").await;
    };
    // Avant d'enregistrer : le bot doit pouvoir publier dans ce salon (jamais de ✅ sans panneau).
    if let Some(problem) = droits::panel_problem(&ix.ctx, channel_id) {
        return say(ix, format!("⚠️ {problem} Rien n'est enregistré.")).await;
    }
    ix.defer(true).await?;
    let before = config::get(db, &guild).await?;
    config::update(db, &guild, &change, DbTime::now()).await?;
    // Nouveau salon : l'ancien panneau disparaît.
    if before.channel_id.as_deref() != Some(channel_id.to_string().as_str()) {
        panel::remove(&ix.ctx, before.channel_id.as_deref(), before.panel_message_id.as_deref()).await;
    }
    let text = match panel::publish(&ix.ctx, &guild, true).await {
        Ok(Ok(())) => format!("✅ Panneau des classements publié dans <#{channel_id}> : il se met à jour tout seul."),
        Ok(Err(problem)) => format!("⚠️ Salon enregistré, mais le panneau n'est pas publié. {problem}"),
        Err(error) => {
            tracing::warn!(%guild, ?error, "panneau des classements : première publication impossible");
            format!(
                "⚠️ Salon enregistré, mais Discord a refusé le panneau : vérifie les droits du bot dans \
                 <#{channel_id}>, puis relance `/config stats salon:`."
            )
        }
    };
    say(ix, text).await
}

/// Réglage affiché par `/config stats` sans option, avec ce qui bloque le panneau.
fn config_text(ctx: &crate::context::Ctx, settings: &config::StatsConfig) -> String {
    let Some(channel) = settings.channel_id.as_deref() else {
        return "Panneau des classements : aucun (`/config stats salon:#…`).".to_owned();
    };
    let problem = crate::discord::messages::parse_id(channel).and_then(|id| droits::panel_problem(ctx, id));
    match problem {
        Some(problem) => format!("Panneau des classements : <#{channel}>\n⚠️ {problem}"),
        None => format!("Panneau des classements : <#{channel}>, mis à jour tout seul."),
    }
}

/// Résultats collectifs sur une ligne.
pub fn collective_line(results: &Collective) -> String {
    format!(
        "Ops : {} réussie(s), {} échouée(s) · Alertes : {} repoussée(s), {} raidée(s), {} fausse(s) alerte(s)",
        results.ops_won, results.ops_lost, results.alerts_repelled, results.alerts_raided, results.false_alarms
    )
}

/// Classement lisible : premiers de la catégorie, place de la personne, résultats du clan.
pub fn board_text(category: Category, period: &str, board: &[Ranked], me: &str, results: &Collective) -> String {
    let period = if category.all_time_only() { service::period_label(None) } else { period.to_owned() };
    let mut lines = vec![format!("## {} {} — {period}", category.emoji(), category.label())];
    if board.is_empty() {
        lines.push("Personne n'est encore classé sur cette période.".to_owned());
    }
    for line in board.iter().take(DISCORD_TOP) {
        lines.push(format!("{}. <@{}> — {}", line.rank, line.user, category.display(line.value)));
    }
    match board.iter().find(|line| line.user == me) {
        Some(line) if line.rank > DISCORD_TOP => {
            lines.push(format!("…\nTa place : **{}ᵉ** ({})", line.rank, category.display(line.value)))
        }
        Some(_) => {}
        None => lines.push("-# Tu n'es pas classé ici.".to_owned()),
    }
    if category == Category::Reactivite {
        lines.push(format!(
            "-# Médiane des délais de « J'arrive », à partir de {} défenses.",
            super::MIN_DEFENSES_FOR_SPEED
        ));
    }
    if category == Category::TempsSteam {
        lines.push(format!("-# {}", super::STEAM_NOTE));
    }
    lines.push(format!("### 🏁 Résultats du clan\n{}", collective_line(results)));
    truncate(&lines.join("\n"), MESSAGE_LIMIT)
}

/// Une ligne de fiche : chaque catégorie, « — » quand rien n'est classé. Sur
/// un cycle (`all_time` faux), sans le temps total Steam, qui vaut pour tous les temps.
fn figures_line(figures: &Figures, all_time: bool) -> String {
    let parts: Vec<String> = Category::ALL
        .into_iter()
        .filter(|category| all_time || !category.all_time_only())
        .map(|category| {
            let value = figures.value(category).map_or_else(|| "—".to_owned(), |v| category.display(v));
            format!("{} {value}", category.emoji())
        })
        .collect();
    parts.join(" · ")
}

/// Fiche d'un membre.
pub fn sheet_text(user: &str, cycle: Option<(&str, &Figures)>, ever: &Figures) -> String {
    let mut lines = vec![format!("## 📊 Fiche de <@{user}>")];
    if let Some((label, figures)) = cycle {
        lines.push(format!("**{label}**\n{}", figures_line(figures, false)));
    }
    lines.push(format!("**Tous les temps**\n{}", figures_line(ever, true)));
    lines.push(
        "-# ⏱️ temps de jeu (mesuré par le bot) · 📋 ops (présent ou retard) · 🛡️ défenses · ⚡ réponse médiane · \
         ⛓️ années de prison · 🎮 temps total Steam (relevé chaque jour)"
            .to_owned(),
    );
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(rank: usize, user: &str, value: i64) -> Ranked {
        Ranked { rank, user: user.to_owned(), value }
    }

    #[test]
    fn a_board_shows_the_top_and_where_i_stand() {
        let board: Vec<Ranked> = (1..=12).map(|n| line(n, &format!("u{n}"), 100 - n as i64)).collect();
        let results = Collective { ops_won: 3, ops_lost: 1, alerts_repelled: 2, ..Collective::default() };
        let text = board_text(Category::Defenses, "Cycle EU-0 1810", &board, "u12", &results);
        assert!(text.starts_with("## 🛡️ Défenses rejointes — Cycle EU-0 1810"), "{text}");
        assert!(text.contains("10. <@u10> — 90 défenses"), "{text}");
        assert!(!text.contains("<@u11>"), "{text}");
        assert!(text.contains("Ta place : **12ᵉ** (88 défenses)"), "{text}");
        assert!(text.contains("Ops : 3 réussie(s), 1 échouée(s) · Alertes : 2 repoussée(s)"), "{text}");
        let empty = board_text(Category::Prison, "Tous les temps", &[], "u1", &Collective::default());
        assert!(empty.contains("Personne n'est encore classé"), "{empty}");
        assert!(empty.contains("Tu n'es pas classé ici."), "{empty}");
    }

    #[test]
    fn the_steam_board_and_its_clan_results_are_all_time() {
        use crate::modules::cycle::service::{Cycle, WipeSource};
        let opened = crate::util::time::utc(2026, 12, 1, 18, 0, 0);
        let cycles = [Cycle::sample("EU-0", WipeSource::Computed, opened, crate::modules::cycle::wipe_after(opened))];
        assert_eq!(shown_cycle(Category::TempsDeJeu, false, &cycles).map(|c| c.id.as_str()), Some("c-EU-0"));
        assert!(shown_cycle(Category::TempsDeJeu, true, &cycles).is_none(), "tous les temps demandé");
        assert!(shown_cycle(Category::TempsSteam, false, &cycles).is_none(), "temps total Steam : tous les temps");
    }

    #[test]
    fn the_steam_board_is_all_time_and_says_where_it_comes_from() {
        let board = [line(1, "u1", 90 * 3600)];
        let text = board_text(Category::TempsSteam, "Cycle EU-0 1810", &board, "u1", &Collective::default());
        assert!(text.starts_with("## 🎮 Temps total Steam — Tous les temps"), "quelle que soit la période : {text}");
        assert!(text.contains("1. <@u1> — 90 h 00 min"), "{text}");
        assert!(text.contains("relevé chaque jour"), "{text}");
        assert!(text.contains("détails de jeu"), "les profils privés ne sont pas classés : {text}");
    }

    #[test]
    fn a_sheet_gives_every_category_for_the_cycle_and_all_time() {
        let cycle = Figures { playtime: 7200, responses: vec![30, 50], ..Figures::default() };
        let ever = Figures {
            playtime: 7200,
            ops_attended: 4,
            responses: vec![30, 50],
            jail_years: 40,
            steam_total: Some(90 * 3600),
        };
        let text = sheet_text("u1", Some(("Cycle EU-0 1810", &cycle)), &ever);
        assert!(
            text.contains("**Cycle EU-0 1810**\n⏱️ 2 h 00 min · 📋 — · 🛡️ 2 défenses · ⚡ 30 s · ⛓️ —\n"),
            "{text}"
        );
        assert!(text.contains("**Tous les temps**\n⏱️ 2 h 00 min · 📋 4 ops"), "{text}");
        assert!(text.contains("⛓️ 40 ans · 🎮 90 h 00 min"), "le temps total Steam, de tous les temps : {text}");
        assert!(text.contains("🎮 temps total Steam"), "{text}");
        assert!(!sheet_text("u1", None, &ever).contains("Cycle"));
    }
}
