//! `/minuteur` : lancer, lister, arrêter, relancer, améliorations, tableau du
//! clan, durées de référence (staff). Les mêmes actions passent par le tableau
//! du clan et le message privé d'échéance (`interactions.rs`).

use super::{
    CUSTOM_MINUTES_MAX, Kind, NAME_MAX, REACTOR_MAX, Setting, TOOLS_MAX, Upgrades, actions, config, duration,
    duration_label, publish, service, views,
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
    util::{
        format::{MESSAGE_LIMIT, bounded_lines, truncate},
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
};
use twilight_util::builder::command::{
    BooleanBuilder, ChannelBuilder, CommandBuilder, IntegerBuilder, StringBuilder, SubCommandBuilder,
};

pub fn definition() -> Command {
    let kinds = Kind::ALL.iter().map(|k| (k.label().to_owned(), k.code().to_owned()));
    let settings = Setting::ALL.iter().map(|s| (truncate(s.label(), 100), s.key().to_owned()));
    CommandBuilder::new(
        "minuteur",
        "Minuteurs de production : culture, labo, cargo, blanchiment…",
        CommandType::ChatInput,
    )
    .contexts([InteractionContextType::Guild])
    .option(
        SubCommandBuilder::new("lancer", "Lance un minuteur ; message privé quand c'est prêt")
            .option(StringBuilder::new("type", "Ce que tu minutes").required(true).choices(kinds))
            .option(StringBuilder::new("nom", "Nom du minuteur (défaut : le type)").max_length(NAME_MAX as u16))
            .option(
                IntegerBuilder::new("minutes", "Durée à la main (défaut : calculée avec tes améliorations)")
                    .min_value(1)
                    .max_value(CUSTOM_MINUTES_MAX),
            ),
    )
    .option(SubCommandBuilder::new("liste", "Tes minuteurs et tes améliorations"))
    .option(
        SubCommandBuilder::new("arreter", "Arrête un de tes minuteurs")
            .option(StringBuilder::new("minuteur", "Minuteur à arrêter").required(true).autocomplete(true)),
    )
    .option(
        SubCommandBuilder::new("relancer", "Relance un de tes minuteurs à partir de maintenant")
            .option(StringBuilder::new("minuteur", "Minuteur à relancer").required(true).autocomplete(true)),
    )
    .option(
        SubCommandBuilder::new("ameliorations", "Mémorise tes améliorations (sans option : affiche)")
            .option(BooleanBuilder::new("ventilateur", "Culture : ventilateur"))
            .option(BooleanBuilder::new("pompe", "Culture : pompe à eau"))
            .option(BooleanBuilder::new("lampe_uv", "Culture : lampe UV"))
            .option(IntegerBuilder::new("reacteur", "Labo : réacteur (1 à 3)").min_value(1).max_value(REACTOR_MAX))
            .option(
                IntegerBuilder::new("outils", "Ouverture de cargo ou de coffre : nombre d'outils (0 à 3)")
                    .min_value(0)
                    .max_value(TOOLS_MAX),
            ),
    )
    .option(SubCommandBuilder::new("clan", "Minuteurs en cours de tout le clan"))
    .option(
        SubCommandBuilder::new("reglage", "Staff : durées de référence du serveur (sans option : affiche)")
            .option(StringBuilder::new("cle", "Réglage à changer").choices(settings))
            .option(
                IntegerBuilder::new("valeur", "Nouvelle valeur (minutes, ou % pour un gain)")
                    .min_value(0)
                    .max_value(CUSTOM_MINUTES_MAX),
            ),
    )
    .build()
}

pub async fn handle(ix: &Ix, options: &Options) -> Result<()> {
    let text = |name: &str| options.string(name);
    match options.sub() {
        "lancer" => {
            let kind = text("type").as_deref().and_then(Kind::from_code).unwrap_or(Kind::Culture);
            start(ix, kind, text("nom").as_deref(), options.integer("minutes")).await
        }
        "liste" => list(ix).await,
        "arreter" => stop(ix, &text("minuteur").unwrap_or_default()).await,
        "relancer" => relaunch(ix, &text("minuteur").unwrap_or_default()).await,
        "ameliorations" => {
            let changes = UpgradeChanges {
                fan: options.boolean("ventilateur"),
                pump: options.boolean("pompe"),
                uv_lamp: options.boolean("lampe_uv"),
                reactor: options.integer("reacteur"),
                tools: options.integer("outils"),
            };
            upgrades(ix, changes).await
        }
        "clan" => clan(ix).await,
        "reglage" => setting(ix, text("cle").as_deref(), options.integer("valeur")).await,
        _ => Ok(()),
    }
}

/// Minuteurs de la personne (`arreter`, `relancer`).
pub async fn autocomplete(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.autocomplete(Vec::new()).await;
    };
    if !permissions::can(ix, Perm::MinuteurUtiliser).await? {
        return ix.autocomplete(Vec::new()).await;
    }
    let typed = options.focused.as_ref().map(|(_, value)| value.to_lowercase()).unwrap_or_default();
    let timers = service::mine(&ix.ctx.db, &guild_id.to_string(), &ix.user_id().to_string()).await?;
    let choices = timers
        .iter()
        .map(|t| {
            let state = if t.is_running() { "en cours" } else { "terminé" };
            (format!("{} — {} ({state})", t.name, t.kind().label()), t.id.clone())
        })
        .filter(|(label, _)| label.to_lowercase().contains(&typed))
        .take(25)
        .map(|(label, id)| choice(&truncate(&label, 100), id))
        .collect();
    ix.autocomplete(choices).await
}

/// Réponse éphémère, en tenant compte d'une réponse différée.
pub async fn say(ix: &Ix, text: impl Into<String>) -> Result<()> {
    let text = truncate(&text.into(), MESSAGE_LIMIT);
    if ix.answered() { ix.edit(Reply::text(text)).await } else { ix.reply(Reply::ephemeral(text)).await }
}

/// Serveur de l'interaction, ou réponse « en serveur uniquement ».
pub async fn guild_of(ix: &Ix) -> Result<Option<String>> {
    match ix.guild_id() {
        Some(guild_id) => Ok(Some(guild_id.to_string())),
        None => ix.reply(Reply::ephemeral(GUILD_ONLY)).await.map(|()| None),
    }
}

/// Droit aux minuteurs et appartenance au clan : rien au nom de quelqu'un d'extérieur.
pub async fn may_act(ix: &Ix) -> Result<bool> {
    Ok(permissions::require(ix, Perm::MinuteurUtiliser).await?
        && permissions::require_member(ix, ix.user_id(), &ix.username()).await?)
}

/// « Culture » lancé : prêt <t:…:R>.
pub fn started_text(timer: &service::Timer) -> String {
    let due = timer.due_at.unix();
    format!(
        "{} **{}** lancé ({}) : prêt <t:{due}:R>, à <t:{due}:t>. Tu recevras un message privé avec « Relancer ».",
        timer.kind().emoji(),
        timer.name,
        duration_label(timer.duration())
    )
}

pub async fn start(ix: &Ix, kind: Kind, name: Option<&str>, minutes: Option<i64>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_act(ix).await? {
        return Ok(());
    }
    match actions::start(&ix.ctx, &guild, &ix.user_id().to_string(), kind, name, minutes).await? {
        Ok(timer) => say(ix, started_text(&timer)).await,
        Err(message) => say(ix, message).await,
    }
}

/// Liste personnelle, avec les menus « Arrêter » et « Relancer ».
pub async fn list(ix: &Ix) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::MinuteurUtiliser).await? {
        return Ok(());
    }
    let me = ix.user_id().to_string();
    let timers = service::mine(&ix.ctx.db, &guild, &me).await?;
    let upgrades = service::upgrades(&ix.ctx.db, &guild, &me).await?;
    let text = truncate(&views::my_list(&timers, &upgrades.label()), MESSAGE_LIMIT);
    ix.reply(Reply::ephemeral(text).with_components(views::my_menus(&timers))).await
}

pub async fn stop(ix: &Ix, id: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    // Arrêter un de ses minuteurs n'enregistre rien : permis sans droit ni rang (un ancien membre arrête
    // les messages privés de ses minuteurs) ; le filtre sur le propriétaire suffit.
    match actions::stop(&ix.ctx, &guild, &ix.user_id().to_string(), id).await? {
        Ok(timer) => say(ix, format!("🛑 Minuteur **{}** arrêté.", timer.name)).await,
        Err(message) => say(ix, message).await,
    }
}

pub async fn relaunch(ix: &Ix, id: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_act(ix).await? {
        return Ok(());
    }
    match actions::relaunch(&ix.ctx, &guild, &ix.user_id().to_string(), id).await? {
        Ok(timer) => say(ix, started_text(&timer)).await,
        Err(message) => say(ix, message).await,
    }
}

/// Améliorations demandées : `None` laisse tel quel.
#[derive(Clone, Copy, Debug, Default)]
pub struct UpgradeChanges {
    pub fan: Option<bool>,
    pub pump: Option<bool>,
    pub uv_lamp: Option<bool>,
    pub reactor: Option<i64>,
    pub tools: Option<i64>,
}

impl UpgradeChanges {
    pub fn is_empty(&self) -> bool {
        self.fan.is_none()
            && self.pump.is_none()
            && self.uv_lamp.is_none()
            && self.reactor.is_none()
            && self.tools.is_none()
    }

    pub fn apply(&self, current: Upgrades) -> Upgrades {
        Upgrades {
            fan: self.fan.unwrap_or(current.fan),
            pump: self.pump.unwrap_or(current.pump),
            uv_lamp: self.uv_lamp.unwrap_or(current.uv_lamp),
            reactor: self.reactor.unwrap_or(current.reactor),
            tools: self.tools.unwrap_or(current.tools),
        }
    }
}

/// Durées des six types pour ces améliorations, une ligne chacun.
fn durations_text(upgrades: &Upgrades, durations: &super::Durations) -> String {
    Kind::ALL
        .iter()
        .map(|kind| {
            format!("{} {} : {}", kind.emoji(), kind.label(), duration_label(duration(*kind, upgrades, durations)))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Affiche ou mémorise les améliorations de la personne.
pub async fn upgrades(ix: &Ix, changes: UpgradeChanges) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    let allowed =
        if changes.is_empty() { permissions::require(ix, Perm::MinuteurUtiliser).await? } else { may_act(ix).await? };
    if !allowed {
        return Ok(());
    }
    let me = ix.user_id().to_string();
    let current = service::upgrades(&ix.ctx.db, &guild, &me).await?;
    let upgrades = changes.apply(current);
    if !changes.is_empty()
        && let Err(message) = actions::save_upgrades(&ix.ctx, &guild, &me, &upgrades).await?
    {
        return say(ix, message).await;
    }
    let durations = service::durations(&ix.ctx.db, &guild).await?;
    let head = if changes.is_empty() { "🔧 Tes améliorations" } else { "🔧 Améliorations mémorisées" };
    say(ix, format!("{head} : {}\n\n{}", upgrades.label(), durations_text(&upgrades, &durations))).await
}

/// Minuteurs en cours de tout le clan.
pub async fn clan(ix: &Ix) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::MinuteurUtiliser).await? {
        return Ok(());
    }
    let timers = service::clan(&ix.ctx.db, &guild).await?;
    let lines: Vec<String> = timers.iter().map(|t| format!("{} · <@{}>", views::timer_line(t), t.user_id)).collect();
    let body = if lines.is_empty() {
        "Aucun minuteur en cours.".to_owned()
    } else {
        bounded_lines(&lines, MESSAGE_LIMIT - 100, |n| format!("… et {n} autre(s) : tout est sur le site"))
    };
    say(ix, format!("⏱️ **Minuteurs du clan**\n{body}")).await
}

/// Affiche les durées de référence, ou en change une (`minuteur.regler`).
pub async fn setting(ix: &Ix, key: Option<&str>, value: Option<i64>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::MinuteurRegler).await? {
        return Ok(());
    }
    let (Some(key), Some(value)) = (key, value) else {
        if key.is_some() || value.is_some() {
            return say(ix, "Donne la clé et la valeur : `/minuteur reglage cle:… valeur:…`.").await;
        }
        let durations = service::durations(&ix.ctx.db, &guild).await?;
        let lines: Vec<String> = Setting::ALL
            .iter()
            .map(|s| {
                let mark = if durations.is_custom(*s) { " (modifié)" } else { "" };
                format!("• {} : **{}**{mark}", s.label(), views::value_label(*s, durations.get(*s)))
            })
            .collect();
        return say(
            ix,
            format!(
                "⏱️ **Durées de référence**\n{}\n\nChanger : `/minuteur reglage cle:… valeur:…`.",
                lines.join("\n")
            ),
        )
        .await;
    };
    let Some(setting) = Setting::from_key(key) else {
        return say(ix, "Réglage inconnu : choisis-le dans la liste de `cle`.").await;
    };
    if !permissions::require_member(ix, ix.user_id(), &ix.username()).await? {
        return Ok(());
    }
    match actions::set_setting(&ix.ctx, &guild, setting, value, &ix.user_id().to_string()).await? {
        Ok((before, after)) => {
            audit::record(
                ix,
                Entry::new(Action::MinuteurReglage, None, views::journal_setting(setting, before, after)),
            )
            .await;
            say(
                ix,
                format!(
                    "⏱️ {} : **{}**. Les minuteurs en cours gardent leur échéance.",
                    setting.label(),
                    views::value_label(setting, after)
                ),
            )
            .await
        }
        Err(message) => say(ix, message).await,
    }
}

/// `/config minuteurs`.
pub fn config_subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new("minuteurs", "Minuteurs : salon du tableau du clan (sans option : affiche)").option(
        ChannelBuilder::new("salon", "Salon du tableau des minuteurs du clan").channel_types([ChannelType::GuildText]),
    )
}

pub async fn config(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    let settings = match options.channel("salon") {
        None => config::get(&ix.ctx.db, &guild).await?,
        Some(channel) => {
            if !ix.has_permission(Permissions::MANAGE_GUILD) {
                return ix.reply(Reply::ephemeral(MANAGE_GUILD_ONLY)).await;
            }
            let settings = config::set_channel(&ix.ctx.db, &guild, &channel.to_string(), DbTime::now()).await?;
            publish::refresh_panel(&ix.ctx, &guild).await;
            settings
        }
    };
    let channel =
        settings.channel_id.map_or("aucun (`/config minuteurs salon:#…`)".to_owned(), |id| format!("<#{id}>"));
    ix.reply(Reply::ephemeral(format!(
        "Tableau des minuteurs : {channel}\nDurées de référence : `/minuteur reglage` (staff)."
    )))
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrade_changes_keep_what_is_not_given() {
        assert!(UpgradeChanges::default().is_empty());
        let current = Upgrades { fan: true, reactor: 2, ..Upgrades::default() };
        let changes = UpgradeChanges { pump: Some(true), tools: Some(3), ..UpgradeChanges::default() };
        assert_eq!(changes.apply(current), Upgrades { fan: true, pump: true, reactor: 2, tools: 3, uv_lamp: false });
        let text = durations_text(&Upgrades::default(), &super::super::Durations::default());
        assert!(text.contains("🌿 Culture : 1 h") && text.contains("📦 Ouverture de cargo : 30 min"), "{text}");
    }
}
