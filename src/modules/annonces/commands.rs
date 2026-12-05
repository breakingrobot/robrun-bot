//! `/annonces` : dernières annonces Steam du jeu, résumé d'un Lead (par un
//! formulaire), relevé immédiat, annonce libre du staff (`staff::commands`).
//! `/config annonces` règle le salon.

use super::{actions, config, service, staff, views};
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
        format::{MESSAGE_LIMIT, truncate},
        time::{DbTime, format_date_label},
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
    BooleanBuilder, ChannelBuilder, CommandBuilder, StringBuilder, SubCommandBuilder,
};

/// Annonces montrées par `/annonces liste` (le site montre tout l'historique).
const LIST_SHOWN: i64 = 10;
/// Annonces proposées par l'autocomplétion de `/annonces resume`.
const CHOICES: i64 = 25;

pub fn definition() -> Command {
    CommandBuilder::new("annonces", "Annonces Steam du jeu, résumés et annonces du staff", CommandType::ChatInput)
        .contexts([InteractionContextType::Guild])
        .option(SubCommandBuilder::new("liste", "Dernières annonces Steam du jeu"))
        .option(
            SubCommandBuilder::new("resume", "Rédige, corrige ou retire le résumé d'une annonce (Lead)")
                .option(StringBuilder::new("annonce", "Annonce à résumer").required(true).autocomplete(true)),
        )
        .option(SubCommandBuilder::new("verifier", "Relève Steam tout de suite et publie les nouvelles annonces"))
        .option(staff::commands::subcommand())
        .build()
}

pub async fn handle(ix: &Ix, options: &Options) -> Result<()> {
    match options.sub() {
        "liste" => list(ix).await,
        "resume" => summary_modal(ix, &options.string("annonce").unwrap_or_default()).await,
        "verifier" => check(ix).await,
        "publier" => staff::commands::open_modal(ix, options).await,
        _ => Ok(()),
    }
}

/// Annonces récentes pour `/annonces resume`, couleurs pour `/annonces publier`.
pub async fn autocomplete(ix: &Ix, options: &Options) -> Result<()> {
    if let Some(("couleur", typed)) = options.focused.as_ref().map(|(name, value)| (name.as_str(), value.as_str())) {
        return staff::commands::autocomplete_color(ix, typed).await;
    }
    let Some(guild_id) = ix.guild_id() else {
        return ix.autocomplete(Vec::new()).await;
    };
    if !permissions::can(ix, Perm::AnnoncesGerer).await? {
        return ix.autocomplete(Vec::new()).await;
    }
    let typed = options.focused.as_ref().map(|(_, value)| value.to_lowercase()).unwrap_or_default();
    let choices = service::list(&ix.ctx.db, &guild_id.to_string(), CHOICES)
        .await?
        .into_iter()
        .map(|a| (format!("{} — {}", a.title, format_date_label(a.published_at)), a.id))
        .filter(|(label, _)| label.to_lowercase().contains(&typed))
        .map(|(label, id)| choice(&truncate(&label, 100), id))
        .collect();
    ix.autocomplete(choices).await
}

/// Réponse éphémère, en tenant compte d'une réponse différée.
async fn say(ix: &Ix, text: impl Into<String>) -> Result<()> {
    let text = truncate(&text.into(), MESSAGE_LIMIT);
    if ix.answered() { ix.edit(Reply::text(text)).await } else { ix.reply(Reply::ephemeral(text)).await }
}

/// Serveur de l'interaction, ou réponse « en serveur uniquement ».
async fn guild_of(ix: &Ix) -> Result<Option<String>> {
    match ix.guild_id() {
        Some(guild_id) => Ok(Some(guild_id.to_string())),
        None => ix.reply(Reply::ephemeral(GUILD_ONLY)).await.map(|()| None),
    }
}

/// Droit de résumer et appartenance au clan : rien au nom de quelqu'un d'extérieur.
async fn may_summarize(ix: &Ix) -> Result<bool> {
    Ok(permissions::require(ix, Perm::AnnoncesGerer).await?
        && permissions::require_member(ix, ix.user_id(), &ix.username()).await?)
}

async fn list(ix: &Ix) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::AnnoncesVoir).await? {
        return Ok(());
    }
    let annonces = service::list(&ix.ctx.db, &guild, LIST_SHOWN).await?;
    let mut lines = vec!["📰 **Annonces Steam du jeu**".to_owned()];
    if annonces.is_empty() {
        lines.push(match config::get(&ix.ctx.db, &guild).await?.channel_id {
            Some(_) => "Aucune annonce relevée pour l'instant.".to_owned(),
            None => actions::NO_CHANNEL.to_owned(),
        });
    }
    lines.extend(annonces.iter().map(views::list_line));
    say(ix, lines.join("\n")).await
}

/// Ouvre le formulaire du résumé, prérempli.
async fn summary_modal(ix: &Ix, id: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_summarize(ix).await? {
        return Ok(());
    }
    let Some(annonce) = service::get(&ix.ctx.db, &guild, id.trim()).await? else {
        return say(ix, actions::NO_ANNONCE).await;
    };
    ix.modal(
        views::cid("summary", &annonce.id),
        truncate(&format!("Résumé : {}", annonce.title), 45),
        vec![views::summary_modal_field(annonce.summary.as_deref())],
    )
    .await
}

/// Enregistre le résumé saisi dans le formulaire.
pub async fn save_summary(ix: &Ix, id: &str, text: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_summarize(ix).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    let annonce = match actions::summarize(&ix.ctx, &guild, id, text, &ix.user_id().to_string()).await? {
        Ok(annonce) => annonce,
        Err(message) => return say(ix, message).await,
    };
    audit::record(ix, Entry::new(Action::AnnonceResume, None, views::journal_summary(&annonce))).await;
    let done = if annonce.summary.is_some() { "📝 Résumé enregistré" } else { "📝 Résumé retiré" };
    let mut text = format!("{done} : **{}**.", annonce.title);
    if let Some(link) = annonce.message_url() {
        text.push_str(&format!("\n{link}"));
    }
    say(ix, text).await
}

/// Relève Steam tout de suite.
async fn check(ix: &Ix) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::AnnoncesGerer).await? {
        return Ok(());
    }
    if config::get(&ix.ctx.db, &guild).await?.channel_id.is_none() {
        return say(ix, actions::NO_CHANNEL).await;
    }
    ix.defer(true).await?;
    match actions::sync_now(&ix.ctx, &guild).await {
        Ok(synced) => say(ix, check_report(synced)).await,
        Err(error) => {
            tracing::warn!(%guild, ?error, "annonces : relevé à la demande impossible");
            say(ix, "Steam ne répond pas : réessaie dans quelques minutes.").await
        }
    }
}

fn check_report(synced: actions::Synced) -> String {
    match (synced.added, synced.published) {
        (0, 0) => "📰 Rien de neuf sur Steam.".to_owned(),
        (added, 0) => format!("📰 {added} annonce(s) ajoutée(s) à l'historique, aucune à publier."),
        (added, published) => format!("📰 {added} annonce(s) relevée(s), {published} publiée(s) dans le salon."),
    }
}

/// `/config annonces`.
pub fn config_subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new("annonces", "Annonces Steam : salon de publication (sans option : affiche)")
        .option(
            ChannelBuilder::new("salon", "Salon où publier les annonces Steam du jeu")
                .channel_types([ChannelType::GuildText, ChannelType::GuildAnnouncement]),
        )
        .option(BooleanBuilder::new("arreter", "Oui : arrête la publication (l'historique reste)"))
}

pub async fn config(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    let channel = options.channel("salon").map(|id| id.to_string());
    let stop = options.boolean("arreter").unwrap_or(false);
    let change = match (channel, stop) {
        (Some(_), true) => {
            let both = "Choisis : `salon:` pour publier, ou `arreter:true` pour arrêter, pas les deux.";
            return ix.reply(Reply::ephemeral(both)).await;
        }
        (Some(channel), false) => Some(config::Change::Channel(channel)),
        (None, true) => Some(config::Change::Stop),
        (None, false) => None,
    };
    let settings = match change {
        None => config::get(&ix.ctx.db, &guild).await?,
        Some(change) => {
            if !ix.has_permission(Permissions::MANAGE_GUILD) {
                return ix.reply(Reply::ephemeral(MANAGE_GUILD_ONLY)).await;
            }
            let settings = config::update(&ix.ctx.db, &guild, &change, DbTime::now()).await?;
            ix.ctx.events.publish(&guild, crate::events::Topic::Annonces);
            if settings.channel_id.is_some() {
                // Premier relevé sans attendre la tâche de fond (appel réseau : hors de la réponse).
                let ctx = std::sync::Arc::clone(&ix.ctx);
                let guild = guild.clone();
                tokio::spawn(async move {
                    if let Err(error) = actions::sync_now(&ctx, &guild).await {
                        tracing::warn!(%guild, ?error, "annonces : premier relevé impossible");
                    }
                });
            }
            settings
        }
    };
    let text = match settings.channel_id {
        Some(channel) => format!(
            "Salon des annonces : <#{channel}>. Les nouvelles annonces Steam y sont publiées (relevé toutes les \
             15 min) ; celles de plus de {} h au réglage vont seulement à l'historique.",
            super::SETUP_GRACE_HOURS
        ),
        None => "Salon des annonces : aucun (`/config annonces salon:#…`). Rien n'est publié.".to_owned(),
    };
    ix.reply(Reply::ephemeral(text)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_check_report_says_what_happened() {
        assert_eq!(check_report(actions::Synced::default()), "📰 Rien de neuf sur Steam.");
        assert!(check_report(actions::Synced { added: 3, published: 0 }).contains("aucune à publier"));
        assert!(check_report(actions::Synced { added: 2, published: 1 }).contains("1 publiée(s)"));
    }
}
