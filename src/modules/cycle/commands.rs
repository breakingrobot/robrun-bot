//! `/cycle` : déclarer le serveur du clan, corriger le wipe, clore, objectifs
//! du jour, proposer et voter pour le prochain serveur de jeu. Les mêmes
//! actions passent par les boutons du panneau (`interactions.rs`).

use super::{
    config, cron,
    input::{self, Choice, InputError, Schedule},
    limiter::{self, Lookup},
    panel::{self, CREDIT, GOAL_MAX, server_label, source_label},
    service::{self, Cycle, Opened, WipeSource},
};
use crate::{
    discord::{
        interaction::{GUILD_ONLY, Ix, MANAGE_GUILD_ONLY, Reply, choice},
        options::Options,
    },
    modules::{
        audit::{self, Action, Entry},
        permissions::{self, Perm},
    },
    util::time::DbTime,
};
use anyhow::Result;
use twilight_model::{
    application::{
        command::{Command, CommandType},
        interaction::InteractionContextType,
    },
    channel::ChannelType,
    guild::Permissions,
};
use twilight_util::builder::command::{
    BooleanBuilder, ChannelBuilder, CommandBuilder, IntegerBuilder, RoleBuilder, StringBuilder, SubCommandBuilder,
};

const DATE_HELP: &str = "Date et heure de Paris : JJ/MM/AAAA HH:MM";

pub fn definition() -> Command {
    let server = |description: &str| StringBuilder::new("serveur", description).required(true).max_length(20);
    let tracked = || server("Serveur de jeu suivi").autocomplete(true);
    CommandBuilder::new("cycle", "Serveur de jeu du clan, wipe, objectifs et vote", CommandType::ChatInput)
        .contexts([InteractionContextType::Guild])
        .option(
            SubCommandBuilder::new("ouvrir", "Déclare le serveur de jeu du clan (wipe estimé si rien n'est saisi)")
                .option(server("Identifiant du serveur de jeu, ex. EU-0 1810"))
                .option(StringBuilder::new("nom", "Nom du serveur de jeu, ex. Burning Peak").max_length(40))
                .option(StringBuilder::new("ouverture", DATE_HELP).max_length(20))
                .option(StringBuilder::new("wipe", DATE_HELP).max_length(20)),
        )
        .option(
            SubCommandBuilder::new("wipe", "Corrige le wipe d'un serveur de jeu (sans date : estimation)")
                .option(tracked())
                .option(StringBuilder::new("date", DATE_HELP).max_length(20)),
        )
        .option(
            SubCommandBuilder::new("clore", "Clôt le cycle d'un serveur de jeu avant son wipe")
                .option(tracked())
                .option(BooleanBuilder::new("bilan", "Publier le bilan dans le salon d'annonce (défaut : oui)")),
        )
        .option(
            SubCommandBuilder::new("objectif", "Fixe l'objectif d'un jour du cycle (sans texte : le retire)")
                .option(IntegerBuilder::new("jour", "Jour du cycle, de 1 à 7").required(true).min_value(1).max_value(7))
                .option(StringBuilder::new("texte", "Objectif du jour").max_length(GOAL_MAX as u16)),
        )
        .option(
            SubCommandBuilder::new("proposer", "Propose un serveur de jeu pour le prochain cycle")
                .option(server("Identifiant du serveur de jeu, ex. EU-0 1810"))
                .option(StringBuilder::new("nom", "Nom du serveur de jeu").max_length(40)),
        )
        .option(SubCommandBuilder::new("voter", "Vote pour le prochain serveur de jeu").option(
            StringBuilder::new("serveur", "Serveur de jeu proposé").required(true).autocomplete(true).max_length(30),
        ))
        .build()
}

pub async fn handle(ix: &Ix, options: &Options) -> Result<()> {
    let text = |name: &str| options.string(name);
    match options.sub() {
        "ouvrir" => {
            let form = Declaration {
                server: text("serveur").unwrap_or_default(),
                name: text("nom"),
                opened: text("ouverture"),
                wipe: text("wipe"),
            };
            declare(ix, form).await
        }
        "wipe" => correct_wipe(ix, &text("serveur").unwrap_or_default(), text("date").as_deref()).await,
        "clore" => close(ix, &text("serveur").unwrap_or_default(), options.boolean("bilan").unwrap_or(true)).await,
        "objectif" => {
            let day = options.integer("jour").and_then(|day| u8::try_from(day).ok()).unwrap_or(0);
            set_goal(ix, day, &text("texte").unwrap_or_default()).await
        }
        "proposer" => propose(ix, &text("serveur").unwrap_or_default(), text("nom").as_deref()).await,
        "voter" => vote(ix, &text("serveur").unwrap_or_default()).await,
        _ => Ok(()),
    }
}

/// Serveurs de jeu suivis (`wipe`, `clore`) ou proposés (`voter`).
pub async fn autocomplete(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.autocomplete(Vec::new()).await;
    };
    // Le serveur de jeu du clan est une donnée réservée aux membres.
    if !permissions::can(ix, Perm::CycleVoter).await? {
        return ix.autocomplete(Vec::new()).await;
    }
    let guild = guild_id.to_string();
    let typed = options.focused.as_ref().map(|(_, value)| value.to_lowercase()).unwrap_or_default();
    let matches = |label: &str| label.to_lowercase().contains(&typed);
    let choices = match options.sub() {
        "voter" => service::tally(&ix.ctx.db, &guild)
            .await?
            .into_iter()
            .map(|t| (format!("{} — {} voix", server_label(&t.server_id, t.server_name.as_deref()), t.votes), t.id))
            .filter(|(label, _)| matches(label))
            .map(|(label, id)| choice(&label, id))
            .take(25)
            .collect(),
        _ => service::active(&ix.ctx.db, &guild)
            .await?
            .into_iter()
            .map(|c| (server_label(&c.server_id, c.server_name.as_deref()), c.id))
            .filter(|(label, _)| matches(label))
            .map(|(label, id)| choice(&label, id))
            .take(25)
            .collect(),
    };
    ix.autocomplete(choices).await
}

/// Réponse éphémère, en tenant compte d'une réponse différée.
async fn respond(ix: &Ix, text: impl Into<String>) -> Result<()> {
    if ix.answered() { ix.edit(Reply::text(text)).await } else { ix.reply(Reply::ephemeral(text)).await }
}

/// Ouverture et wipe d'après ROB RUN Status, ou le message à montrer.
async fn estimate_for(server_id: &str, now: DbTime) -> std::result::Result<Schedule, String> {
    const TYPE_IT: &str = "saisis l'ouverture ou le wipe (`JJ/MM/AAAA HH:MM`, heure de Paris).";
    match limiter::lookup(server_id).await {
        Ok(Lookup::Answer(Some(estimate))) => Ok(input::from_estimate(estimate, now)),
        Ok(Lookup::Answer(None)) => Err(format!("ROB RUN Status ne connaît pas encore {server_id} : {TYPE_IT}")),
        Ok(Lookup::Busy(left)) => Err(format!(
            "ROB RUN Status n'accepte qu'une requête par minute et vient d'être interrogé : réessaie dans {} s, ou {TYPE_IT}",
            left.as_secs().max(1)
        )),
        Err(error) => {
            tracing::warn!(%server_id, ?error, "ROB RUN Status : estimation impossible");
            Err(format!("ROB RUN Status ne répond pas : {TYPE_IT}"))
        }
    }
}

/// Ce qui a été saisi pour déclarer le serveur du clan.
pub struct Declaration {
    pub server: String,
    pub name: Option<String>,
    pub opened: Option<String>,
    pub wipe: Option<String>,
}

/// Déclare le serveur de jeu du clan et ouvre son cycle.
pub async fn declare(ix: &Ix, form: Declaration) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    if !permissions::require(ix, Perm::CycleGerer).await? {
        return Ok(());
    }
    let guild = guild_id.to_string();
    let now = DbTime::now();
    let read = || -> std::result::Result<_, InputError> {
        let server_id = input::server_id(&form.server)?;
        let opened = input::moment("Ouverture", form.opened.as_deref())?;
        let wipe = input::moment("Wipe", form.wipe.as_deref())?;
        Ok((server_id, input::choose(opened, wipe, now)?))
    };
    let (server_id, choice) = match read() {
        Ok(read) => read,
        Err(error) => return respond(ix, error.message()).await,
    };
    let schedule = match choice {
        Choice::Ready(schedule) => schedule,
        Choice::AskEstimate => {
            ix.defer(true).await?;
            match estimate_for(&server_id, now).await {
                Ok(schedule) => schedule,
                Err(message) => return respond(ix, message).await,
            }
        }
    };
    let name = input::server_name(form.name.as_deref());
    let by = ix.user_id().to_string();
    let new = service::NewCycle {
        guild: &guild,
        server_id: &server_id,
        server_name: name.as_deref(),
        opened_at: schedule.opened,
        wipe_at: schedule.wipe,
        source: schedule.source,
        by: &by,
    };
    let cycle = match service::open(&ix.ctx.db, new, now).await? {
        Opened::New(cycle) => cycle,
        Opened::Already(cycle) => {
            let wipe = cycle.wipe_at.unix();
            return respond(
                ix,
                format!(
                    "**{}** est déjà suivi : wipe <t:{wipe}:f> (<t:{wipe}:R>). Corrige-le avec `/cycle wipe`.",
                    server_label(&cycle.server_id, cycle.server_name.as_deref())
                ),
            )
            .await;
        }
    };
    let label = server_label(&cycle.server_id, cycle.server_name.as_deref());
    let wipe = cycle.wipe_at.unix();
    audit::record(
        ix,
        Entry::new(
            Action::CycleOpen,
            None,
            format!("**{label}** · wipe <t:{wipe}:f> ({})", source_label(schedule.source)),
        ),
    )
    .await;
    crate::modules::panneaux::clan_changed(&ix.ctx, &guild).await;
    // Nouveau cycle : le panneau des classements y passe.
    crate::modules::stats::panel::request(&guild);
    let mut message = format!(
        "🎯 Serveur du clan déclaré : **{label}**.\nOuverture <t:{}:f> · wipe <t:{wipe}:f> (<t:{wipe}:R>), {}.",
        cycle.opened_at.unix(),
        source_label(schedule.source)
    );
    if schedule.source == WipeSource::Estimate {
        message.push_str(&format!("\n-# {CREDIT}"));
    }
    respond(ix, message).await
}

/// Cycle en cours désigné par son identifiant (autocomplétion) ou par
/// l'identifiant du serveur de jeu saisi à la main.
async fn find_active(ix: &Ix, guild: &str, raw: &str) -> Result<Option<Cycle>> {
    let server_id = super::normalize_server_id(raw);
    Ok(service::active(&ix.ctx.db, guild)
        .await?
        .into_iter()
        .find(|c| c.id == raw.trim() || server_id.as_deref() == Some(c.server_id.as_str())))
}

const NOT_TRACKED: &str = "Ce serveur de jeu n'est pas suivi : choisis-le dans la liste proposée.";

/// Corrige le wipe d'un cycle : date saisie (« manuel ») ou estimation.
pub async fn correct_wipe(ix: &Ix, raw: &str, date: Option<&str>) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    if !permissions::require(ix, Perm::CycleGerer).await? {
        return Ok(());
    }
    let guild = guild_id.to_string();
    let now = DbTime::now();
    let Some(cycle) = find_active(ix, &guild, raw).await? else {
        return respond(ix, NOT_TRACKED).await;
    };
    let (wipe, source) = match input::moment("Wipe", date) {
        Err(error) => return respond(ix, error.message()).await,
        Ok(Some(wipe)) if wipe <= now => return respond(ix, InputError::WipePassed.message()).await,
        Ok(Some(wipe)) => (wipe, WipeSource::Manual),
        Ok(None) => {
            ix.defer(true).await?;
            match estimate_for(&cycle.server_id, now).await {
                Ok(schedule) => (schedule.wipe, WipeSource::Estimate),
                Err(message) => return respond(ix, message).await,
            }
        }
    };
    if !service::set_wipe(&ix.ctx.db, &guild, &cycle.id, wipe, source, now).await? {
        return respond(ix, InputError::WipeBeforeOpening.message()).await;
    }
    let label = server_label(&cycle.server_id, cycle.server_name.as_deref());
    let unix = wipe.unix();
    audit::record(
        ix,
        Entry::new(
            Action::CycleUpdate,
            None,
            format!("**{label}** · wipe <t:{}:f> → <t:{unix}:f> ({})", cycle.wipe_at.unix(), source_label(source)),
        ),
    )
    .await;
    panel::refresh(&ix.ctx, &guild).await;
    let mut message = format!("⏳ Wipe de **{label}** : <t:{unix}:f> (<t:{unix}:R>), {}.", source_label(source));
    if source == WipeSource::Estimate {
        message.push_str(&format!("\n-# {CREDIT}"));
    }
    respond(ix, message).await
}

/// Clôt un cycle avant son wipe, avec ou sans bilan.
pub async fn close(ix: &Ix, raw: &str, with_summary: bool) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    if !permissions::require(ix, Perm::CycleGerer).await? {
        return Ok(());
    }
    let guild = guild_id.to_string();
    let Some(cycle) = find_active(ix, &guild, raw).await? else {
        return respond(ix, NOT_TRACKED).await;
    };
    ix.defer(true).await?;
    if !cron::close_now(&ix.ctx, &guild, &cycle, DbTime::now(), with_summary).await? {
        return respond(ix, "Ce cycle est déjà clos.").await;
    }
    let label = server_label(&cycle.server_id, cycle.server_name.as_deref());
    let bilan = if with_summary { "avec bilan" } else { "sans bilan" };
    audit::record(ix, Entry::new(Action::CycleClose, None, format!("**{label}** ({bilan})"))).await;
    crate::modules::panneaux::clan_changed(&ix.ctx, &guild).await;
    // Cycle clos : le panneau des classements rappelle ses distinctions.
    crate::modules::stats::panel::request(&guild);
    respond(ix, format!("🏁 Cycle de **{label}** clos ({bilan}). Il reste consultable dans l'archive du site.")).await
}

/// Fixe (ou retire, texte vide) l'objectif d'un jour du cycle.
pub async fn set_goal(ix: &Ix, day: u8, text: &str) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    if !permissions::require(ix, Perm::CycleObjectifs).await? {
        return Ok(());
    }
    let guild = guild_id.to_string();
    let text: String = text.trim().chars().take(GOAL_MAX).collect();
    if !service::set_goal(&ix.ctx.db, &guild, day, &text).await? {
        return respond(ix, "Choisis un jour du cycle, de 1 à 7.").await;
    }
    let summary = if text.is_empty() { format!("J{day} retiré") } else { format!("J{day} : {text}") };
    audit::record(ix, Entry::new(Action::CycleUpdate, None, format!("Objectif {summary}"))).await;
    panel::refresh(&ix.ctx, &guild).await;
    respond(ix, format!("🗓️ Objectif {summary}.")).await
}

/// Propose un serveur de jeu pour le prochain cycle.
pub async fn propose(ix: &Ix, raw: &str, name: Option<&str>) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    if !permissions::require(ix, Perm::CycleVoter).await? {
        return Ok(());
    }
    let server_id = match input::server_id(raw) {
        Ok(id) => id,
        Err(error) => return respond(ix, error.message()).await,
    };
    let guild = guild_id.to_string();
    let name = input::server_name(name);
    let by = ix.user_id().to_string();
    service::propose(&ix.ctx.db, &guild, &server_id, name.as_deref(), &by, DbTime::now()).await?;
    panel::refresh(&ix.ctx, &guild).await;
    respond(
        ix,
        format!(
            "🗳️ **{}** est proposé pour le prochain cycle. Vote avec le menu du panneau ou `/cycle voter`.",
            server_label(&server_id, name.as_deref())
        ),
    )
    .await
}

/// Donne la voix du membre à une proposition (identifiant ou serveur de jeu).
pub async fn vote(ix: &Ix, raw: &str) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    if !permissions::require(ix, Perm::CycleVoter).await? {
        return Ok(());
    }
    let guild = guild_id.to_string();
    let server_id = super::normalize_server_id(raw);
    let proposal = service::tally(&ix.ctx.db, &guild)
        .await?
        .into_iter()
        .find(|t| t.id == raw.trim() || server_id.as_deref() == Some(t.server_id.as_str()));
    let Some(proposal) = proposal else {
        return respond(ix, "Ce serveur de jeu n'est pas proposé : propose-le d'abord avec `/cycle proposer`.").await;
    };
    if !service::vote(&ix.ctx.db, &guild, &ix.user_id().to_string(), &proposal.id).await? {
        return respond(ix, "Cette proposition n'existe plus.").await;
    }
    panel::refresh(&ix.ctx, &guild).await;
    respond(ix, format!("✅ Ta voix va à **{}**.", server_label(&proposal.server_id, proposal.server_name.as_deref())))
        .await
}

/// `/config cycle`.
pub fn config_subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new("cycle", "Cycle : panneau « Serveur du clan », annonces du wipe")
        .option(
            ChannelBuilder::new("salon_panneau", "Salon du panneau « Serveur du clan »")
                .channel_types([ChannelType::GuildText]),
        )
        .option(
            ChannelBuilder::new("salon_annonce", "Salon des rappels de wipe et du bilan")
                .channel_types([ChannelType::GuildText, ChannelType::GuildAnnouncement]),
        )
        .option(RoleBuilder::new("role", "Rôle mentionné dans les rappels de wipe"))
}

pub async fn config(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    let guild = guild_id.to_string();
    let changes = config::Changes {
        panel_channel_id: options.channel("salon_panneau").map(|id| id.to_string()),
        announce_channel_id: options.channel("salon_annonce").map(|id| id.to_string()),
        announce_role_id: options.role("role").map(|id| id.to_string()),
    };
    let unchanged = changes.panel_channel_id.is_none()
        && changes.announce_channel_id.is_none()
        && changes.announce_role_id.is_none();
    let settings = if unchanged {
        config::get(&ix.ctx.db, &guild).await?
    } else {
        if !ix.has_permission(Permissions::MANAGE_GUILD) {
            return ix.reply(Reply::ephemeral(MANAGE_GUILD_ONLY)).await;
        }
        let settings = config::update(&ix.ctx.db, &guild, &changes, DbTime::now()).await?;
        if changes.panel_channel_id.is_some() {
            panel::refresh(&ix.ctx, &guild).await;
        }
        settings
    };
    let show = |value: &Option<String>, format: fn(&str) -> String, unset: &str| {
        value.as_deref().map_or_else(|| unset.to_owned(), format)
    };
    let lines = [
        format!(
            "Panneau « Serveur du clan » : {}",
            show(&settings.panel_channel_id, |id| format!("<#{id}>"), "aucun (`/config cycle salon_panneau:#…`)")
        ),
        format!(
            "Rappels de wipe et bilan : {}",
            show(
                &settings.announce_channel_id,
                |id| format!("<#{id}>"),
                "aucun salon (`/config cycle salon_annonce:#…`)"
            )
        ),
        format!(
            "Rôle mentionné : {}",
            show(&settings.announce_role_id, |id| format!("<@&{id}>"), "aucun (`/config cycle role:@…`)")
        ),
    ];
    ix.reply(Reply::ephemeral(lines.join("\n"))).await
}
