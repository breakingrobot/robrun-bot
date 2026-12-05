//! `/mates` : chercher des mates, rejoindre, quitter, clore, s'abonner à une
//! activité, voir les recherches. Les mêmes actions passent par le panneau et
//! les boutons de chaque recherche (`interactions.rs`).

use super::{
    ACTIVITIES, Activity, GROUP_MAX, GROUP_MIN, NOTE_MAX, actions, config, publish,
    service::{self, Search},
    views,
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
};
use twilight_util::builder::command::{
    ChannelBuilder, CommandBuilder, IntegerBuilder, StringBuilder, SubCommandBuilder,
};

fn activity_option(description: &str) -> StringBuilder {
    StringBuilder::new("activite", description)
        .required(true)
        .choices(ACTIVITIES.iter().map(|a| (a.label.to_owned(), a.code.to_owned())))
}

pub fn definition() -> Command {
    CommandBuilder::new("mates", "Recherche de mates : trouver avec qui jouer", CommandType::ChatInput)
        .contexts([InteractionContextType::Guild])
        .option(
            SubCommandBuilder::new("chercher", "Cherche des mates pour une activité")
                .option(activity_option("Activité"))
                .option(
                    IntegerBuilder::new("joueurs", "Joueurs voulus, toi compris (défaut : selon l'activité)")
                        .min_value(GROUP_MIN)
                        .max_value(GROUP_MAX),
                )
                .option(
                    StringBuilder::new("precision", "Précision facultative (lieu, matériel…)")
                        .max_length(NOTE_MAX as u16),
                ),
        )
        .option(
            SubCommandBuilder::new("rejoindre", "Rejoint une recherche en cours")
                .option(StringBuilder::new("recherche", "Recherche à rejoindre").required(true).autocomplete(true)),
        )
        .option(SubCommandBuilder::new("quitter", "Quitte ta recherche en cours (lancée par toi : l'annule)"))
        .option(
            SubCommandBuilder::new("clore", "Clôt une recherche (la tienne ; staff : toute recherche)")
                .option(StringBuilder::new("recherche", "Recherche à clore").required(true).autocomplete(true)),
        )
        .option(
            SubCommandBuilder::new("abonnement", "Active ou coupe l'appel pour une activité")
                .option(activity_option("Activité à suivre ou à ne plus suivre")),
        )
        .option(SubCommandBuilder::new("liste", "Recherches en cours, tes abonnements et les joueurs seuls en jeu"))
        .build()
}

pub async fn handle(ix: &Ix, options: &Options) -> Result<()> {
    let text = |name: &str| options.string(name);
    match options.sub() {
        "chercher" => {
            let activity = text("activite").unwrap_or_default();
            launch(ix, &activity, options.integer("joueurs"), text("precision").as_deref()).await
        }
        "rejoindre" => join(ix, &text("recherche").unwrap_or_default()).await,
        "quitter" => leave(ix, None).await,
        "clore" => close(ix, &text("recherche").unwrap_or_default()).await,
        "abonnement" => toggle_subscription(ix, &text("activite").unwrap_or_default()).await,
        "liste" => list(ix).await,
        _ => Ok(()),
    }
}

/// Recherches à rejoindre (`rejoindre`) ou à clore (`clore`).
pub async fn autocomplete(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.autocomplete(Vec::new()).await;
    };
    if !permissions::can(ix, Perm::MatesChercher).await? {
        return ix.autocomplete(Vec::new()).await;
    }
    let guild = guild_id.to_string();
    let typed = options.focused.as_ref().map(|(_, value)| value.to_lowercase()).unwrap_or_default();
    let joining = options.sub() == "rejoindre";
    let manager = permissions::can(ix, Perm::MatesGerer).await?;
    let me = ix.user_id().to_string();
    let mut choices = Vec::new();
    for search in service::active(&ix.ctx.db, &guild).await? {
        let shown = if joining { search.is_searching() } else { manager || search.host_id == me };
        if !shown {
            continue;
        }
        let members = service::members(&ix.ctx.db, &guild, &search.id).await?.len();
        let label = views::search_label(&search, members);
        if label.to_lowercase().contains(&typed) {
            choices.push(choice(&truncate(&label, 100), search.id.clone()));
        }
        if choices.len() == 25 {
            break;
        }
    }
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

/// Droit de chercher et appartenance au clan : rien au nom de quelqu'un d'extérieur.
pub async fn may_act(ix: &Ix) -> Result<bool> {
    Ok(permissions::require(ix, Perm::MatesChercher).await?
        && permissions::require_member(ix, ix.user_id(), &ix.username()).await?)
}

async fn message_link(ix: &Ix, search: &Search) -> Result<Option<String>> {
    let channel = config::get(&ix.ctx.db, &search.guild_id).await?.channel_id;
    Ok(publish::link(channel.as_deref(), search))
}

/// Joueurs en jeu sans équipe connectée, en mentions (sans les appeler).
async fn suggestions_line(ix: &Ix, guild: &str) -> Result<Option<String>> {
    let lonely = actions::suggestions(&ix.ctx, guild, &ix.user_id().to_string()).await?;
    if lonely.is_empty() {
        return Ok(None);
    }
    let shown: Vec<String> = lonely.iter().take(10).map(|user| format!("<@{user}>")).collect();
    let more = lonely.len().saturating_sub(shown.len());
    let mut line = format!("🕹️ En jeu sans équipe connectée : {}", shown.join(", "));
    if more > 0 {
        line.push_str(&format!(" et {more} autre(s)"));
    }
    Ok(Some(line))
}

/// Lance une recherche.
pub async fn launch(ix: &Ix, activity: &str, size: Option<i64>, note: Option<&str>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_act(ix).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    let me = ix.user_id().to_string();
    let search = match actions::launch(&ix.ctx, &guild, (activity, size, note), &me).await? {
        Ok(search) => search,
        Err(message) => return say(ix, message).await,
    };
    audit::record(ix, Entry::new(Action::MatesSearch, None, views::journal_launched(&search))).await;
    let mut text = format!(
        "🎮 Recherche lancée : **{}** ({} joueurs). Les abonnés de l'activité sont appelés ; elle se termine seule \
         au bout d'une heure sans groupe complet.",
        views::search_title(&search),
        search.size
    );
    match message_link(ix, &search).await? {
        Some(link) => text.push_str(&format!("\n{link}")),
        None => {
            text.push_str("\nAucun salon des recherches n'est réglé : un admin le règle avec `/config mates salon:#…`.")
        }
    }
    if let Some(line) = suggestions_line(ix, &guild).await? {
        text.push_str(&format!("\n{line}"));
    }
    say(ix, text).await
}

/// Prend une place dans une recherche.
pub async fn join(ix: &Ix, search_id: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_act(ix).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    match actions::join(&ix.ctx, &guild, search_id.trim(), &ix.user_id().to_string()).await? {
        Ok(search) => {
            let mut text = format!("🙋 Tu rejoins **{}**.", views::search_title(&search));
            if search.filled_at.is_some() {
                text.push_str(" Le groupe est complet !");
                if let Some(voice) = &search.voice_channel_id {
                    text.push_str(&format!(" Vocal : <#{voice}>."));
                }
            }
            say(ix, text).await
        }
        Err(message) => say(ix, message).await,
    }
}

/// Quitte une recherche (`None` : celle en cours de la personne).
pub async fn leave(ix: &Ix, search_id: Option<&str>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_act(ix).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    let me = ix.user_id().to_string();
    let left = match search_id {
        Some(id) => actions::leave(&ix.ctx, &guild, id.trim(), &me).await?,
        None => actions::leave_current(&ix.ctx, &guild, &me).await?,
    };
    match left {
        Ok(search) if search.closed_at.is_some() => {
            audit::record(ix, Entry::new(Action::MatesClose, None, views::journal_closed(&search))).await;
            say(ix, format!("🏁 Ta recherche **{}** est annulée.", views::search_title(&search))).await
        }
        Ok(search) => say(ix, format!("🚪 Tu quittes **{}**.", views::search_title(&search))).await,
        Err(message) => say(ix, message).await,
    }
}

/// Clôt une recherche : son lanceur ou le staff.
pub async fn close(ix: &Ix, search_id: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_act(ix).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    let manager = permissions::can(ix, Perm::MatesGerer).await?;
    let me = ix.user_id().to_string();
    match actions::close(&ix.ctx, &guild, search_id.trim(), &me, manager).await? {
        Ok(search) => {
            audit::record(ix, Entry::new(Action::MatesClose, None, views::journal_closed(&search))).await;
            say(ix, format!("🏁 Recherche close : **{}**.", views::search_title(&search))).await
        }
        Err(message) => say(ix, message).await,
    }
}

/// Active ou coupe l'abonnement à une activité.
pub async fn toggle_subscription(ix: &Ix, code: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_act(ix).await? {
        return Ok(());
    }
    let Some(activity) = Activity::find(code) else {
        return say(ix, "Activité inconnue : choisis-la dans la liste.").await;
    };
    let me = ix.user_id().to_string();
    let on = service::toggle_subscription(&ix.ctx.db, &guild, &me, activity.code, DbTime::now()).await?;
    ix.ctx.events.publish(&guild, crate::events::Topic::Mates);
    say(
        ix,
        if on {
            format!("🔔 Abonné à **{}** : tu seras appelé à chaque nouvelle recherche.", activity.title())
        } else {
            format!("🔕 Plus d'appel pour **{}**.", activity.title())
        },
    )
    .await
}

/// Remplace les abonnements (menu du panneau) ; renvoie le texte de confirmation.
pub async fn set_subscriptions(ix: &Ix, codes: &[String]) -> Result<Option<String>> {
    let Some(guild) = guild_of(ix).await? else { return Ok(None) };
    if !may_act(ix).await? {
        return Ok(None);
    }
    Ok(Some(match actions::set_subscriptions(&ix.ctx, &guild, &ix.user_id().to_string(), codes).await? {
        Ok(codes) => subscriptions_text(&codes),
        Err(message) => message,
    }))
}

/// « 🔔 Abonnements : 💰 Braquage, 📦 Ouverture de cargo ».
pub fn subscriptions_text(codes: &[String]) -> String {
    if codes.is_empty() {
        return "🔕 Aucun abonnement : tu n'es appelé pour aucune activité.".to_owned();
    }
    let titles: Vec<String> = codes.iter().map(|code| Activity::title_of(code)).collect();
    format!("🔔 Abonnements : {}.", titles.join(", "))
}

/// Recherches en cours, abonnements de la personne, joueurs seuls en jeu.
pub async fn list(ix: &Ix) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::MatesChercher).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    let channel = config::get(&ix.ctx.db, &guild).await?.channel_id;
    let mut lines = vec!["🎮 **Recherches en cours**".to_owned()];
    let searches = service::active(&ix.ctx.db, &guild).await?;
    if searches.is_empty() {
        lines.push("Aucune : lance la tienne avec `/mates chercher`.".to_owned());
    }
    for search in &searches {
        let members = service::members(&ix.ctx.db, &guild, &search.id).await?;
        let title = match publish::link(channel.as_deref(), search) {
            Some(link) => format!("[{}]({link})", views::search_title(search)),
            None => views::search_title(search),
        };
        let state = if search.filled_at.is_some() { " · complet" } else { "" };
        lines.push(format!("• {title} — <@{}> · {}/{}{state}", search.host_id, members.len(), search.size));
    }
    lines.push(String::new());
    let mine = service::subscriptions(&ix.ctx.db, &guild, &ix.user_id().to_string()).await?;
    lines.push(subscriptions_text(&mine));
    if let Some(line) = suggestions_line(ix, &guild).await? {
        lines.push(line);
    }
    say(ix, lines.join("\n")).await
}

/// `/config mates`.
pub fn config_subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new("mates", "Recherche de mates : salon du panneau et des appels (sans option : affiche)")
        .option(
            ChannelBuilder::new("salon", "Salon du panneau, où chaque recherche est publiée")
                .channel_types([ChannelType::GuildText]),
        )
}

pub async fn config(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    let settings = match options.channel("salon") {
        Some(channel) => {
            if !ix.has_permission(Permissions::MANAGE_GUILD) {
                return ix.reply(Reply::ephemeral(MANAGE_GUILD_ONLY)).await;
            }
            let settings = config::set_channel(&ix.ctx.db, &guild, &channel.to_string(), DbTime::now()).await?;
            publish::refresh_panel(&ix.ctx, &guild).await;
            settings
        }
        None => config::get(&ix.ctx.db, &guild).await?,
    };
    let voice = crate::modules::vocaux::service::config(&ix.ctx.db, &guild).await?.category_id;
    let lines = [
        format!(
            "Salon des recherches : {}",
            settings.channel_id.map_or("aucun (`/config mates salon:#…`)".to_owned(), |id| format!("<#{id}>"))
        ),
        format!(
            "Vocaux de groupe : {}",
            voice.map_or("pas de vocal (`/config vocal categorie:…`)".to_owned(), |id| {
                format!("catégorie <#{id}> des vocaux à la demande")
            })
        ),
    ];
    ix.reply(Reply::ephemeral(lines.join("\n"))).await
}
