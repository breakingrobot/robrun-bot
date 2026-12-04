//! `/equipe …` : les boutons du panneau en commandes, avec autocomplétion,
//! et `/config equipes`.

use super::{
    actions, config, panel,
    service::{NAME_MAX, Role, SLOT_MAX},
    views,
};
use crate::{
    discord::{
        interaction::{GUILD_ONLY, Ix, MANAGE_GUILD_ONLY, Reply, choice},
        options::Options,
    },
    util::format::truncate,
};
use anyhow::Result;
use twilight_model::application::{
    command::{Command, CommandType},
    interaction::InteractionContextType,
};
use twilight_model::{channel::ChannelType, guild::Permissions};
use twilight_util::builder::command::{
    BooleanBuilder, ChannelBuilder, CommandBuilder, StringBuilder, SubCommandBuilder, UserBuilder,
};

fn team_option(required: bool) -> StringBuilder {
    StringBuilder::new("equipe", "Équipe (cycles en cours)").autocomplete(true).required(required)
}

fn cycle_option() -> StringBuilder {
    StringBuilder::new("serveur", "Serveur de jeu, s'il y en a plusieurs en cours").autocomplete(true)
}

pub fn definition() -> Command {
    CommandBuilder::new("equipe", "Équipes du clan : rejoindre, quitter, créer, gérer", CommandType::ChatInput)
        .contexts([InteractionContextType::Guild])
        .option(
            SubCommandBuilder::new("creer", "Fonde une équipe : tu en es titulaire et capitaine")
                .option(StringBuilder::new("nom", "Nom de l'équipe").required(true).max_length(NAME_MAX as u16))
                .option(StringBuilder::new("couleur", "Couleur en hexadécimal (#FF8800)").max_length(7))
                .option(cycle_option()),
        )
        .option(
            SubCommandBuilder::new("rejoindre", "Rejoins une équipe comme titulaire ou remplaçant")
                .option(team_option(true))
                .option(
                    StringBuilder::new("place", "Titulaire (par défaut) ou remplaçant")
                        .choices([("Titulaire", "titulaire"), ("Remplaçant", "remplacant")]),
                ),
        )
        .option(SubCommandBuilder::new("quitter", "Quitte une équipe").option(team_option(false)))
        .option(SubCommandBuilder::new("mon-equipe", "Ton équipe, ses membres et les gestes du capitaine"))
        .option(SubCommandBuilder::new("reserve", "Entre dans la réserve du clan, ou sors-en").option(cycle_option()))
        .option(
            SubCommandBuilder::new("creneau", "Ton créneau habituel (sans texte : le retire)")
                .option(StringBuilder::new("texte", "Par exemple : 21 h - 1 h").max_length(SLOT_MAX as u16)),
        )
        .option(
            SubCommandBuilder::new("modifier", "Change le nom ou la couleur d'une équipe (capitaine ou staff)")
                .option(team_option(true))
                .option(StringBuilder::new("nom", "Nouveau nom").max_length(NAME_MAX as u16))
                .option(StringBuilder::new("couleur", "Nouvelle couleur en hexadécimal (#FF8800)").max_length(7)),
        )
        .option(
            SubCommandBuilder::new("capitaine", "Nomme le capitaine d'une équipe (capitaine ou staff)")
                .option(team_option(true))
                .option(UserBuilder::new("membre", "Membre de l'équipe").required(true)),
        )
        .option(
            SubCommandBuilder::new("retirer", "Retire un membre d'une équipe (capitaine ou staff)")
                .option(team_option(true))
                .option(UserBuilder::new("membre", "Membre à retirer").required(true)),
        )
        .option(SubCommandBuilder::new("staff", "Gestion des équipes par le staff"))
        .option(SubCommandBuilder::new("completer", "Place la réserve sur les places de titulaire libres (staff)"))
        .option(
            SubCommandBuilder::new("supprimer", "Supprime une équipe et ses salons (staff)").option(team_option(true)),
        )
        .option(
            SubCommandBuilder::new("reconduire", "Reconduit les équipes du cycle précédent (staff)")
                .option(cycle_option()),
        )
        .build()
}

pub async fn handle(ix: &Ix, options: &Options) -> Result<()> {
    let team = options.string("equipe");
    let team = team.as_deref().unwrap_or_default();
    let cycle = options.string("serveur");
    let member = options.user("membre").map(|id| id.to_string());
    match (options.sub(), member.as_deref()) {
        ("creer", _) => {
            let name = options.string("nom").unwrap_or_default();
            let color = options.string("couleur").unwrap_or_default();
            actions::create(ix, cycle.as_deref(), &name, &color).await
        }
        ("rejoindre", _) => {
            let role = match options.string("place").as_deref() {
                Some("remplacant") => Role::Remplacant,
                _ => Role::Titulaire,
            };
            actions::join(ix, team, role).await
        }
        ("quitter", _) => actions::leave(ix, (!team.is_empty()).then_some(team)).await,
        ("mon-equipe", _) => actions::my_teams(ix).await,
        ("reserve", _) => actions::reserve(ix, cycle.as_deref()).await,
        ("creneau", _) => actions::set_slot(ix, &options.string("texte").unwrap_or_default()).await,
        ("modifier", _) => {
            let name = options.string("nom");
            let color = options.string("couleur");
            actions::edit(ix, team, name.as_deref(), color.as_deref()).await
        }
        ("capitaine", Some(member)) => actions::set_captain(ix, team, member).await,
        ("retirer", Some(member)) => actions::remove(ix, team, member).await,
        ("staff", _) => actions::staff(ix).await,
        ("completer", _) => actions::autofill(ix).await,
        ("supprimer", _) => actions::ask_delete(ix, team).await,
        ("reconduire", _) => actions::renew(ix, cycle.as_deref()).await,
        _ => Ok(()),
    }
}

/// Autocomplétion des équipes et des serveurs de jeu en cours.
pub async fn autocomplete(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.autocomplete(Vec::new()).await;
    };
    let Some((name, typed)) = &options.focused else {
        return ix.autocomplete(Vec::new()).await;
    };
    let typed = typed.to_lowercase();
    let boards = panel::boards(&ix.ctx.db, &guild_id.to_string()).await?;
    let several = boards.len() > 1;
    let choices = match name.as_str() {
        "equipe" => views::listed(&boards)
            .into_iter()
            .filter(|entry| entry.team.name.to_lowercase().contains(&typed))
            .take(25)
            .map(|entry| {
                let label = if several {
                    format!("{} — {}", entry.team.name, entry.cycle.label)
                } else {
                    entry.team.name.clone()
                };
                choice(&label, entry.team.id.clone())
            })
            .collect(),
        "serveur" => boards
            .iter()
            .filter(|board| board.cycle.label.to_lowercase().contains(&typed))
            .take(25)
            .map(|board| choice(&board.cycle.label, board.cycle.id.clone()))
            .collect(),
        _ => Vec::new(),
    };
    ix.autocomplete(choices).await
}

/// `/config equipes`.
pub fn config_subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new("equipes", "Équipes : panneau, vocaux et fils d'équipe (sans option : affiche)")
        .option(ChannelBuilder::new("salon", "Salon du panneau des équipes").channel_types([ChannelType::GuildText]))
        .option(
            ChannelBuilder::new("categorie_vocaux", "Catégorie des vocaux d'équipe (3 places)")
                .channel_types([ChannelType::GuildCategory]),
        )
        .option(
            ChannelBuilder::new("salon_fils", "Salon où créer les fils privés des équipes")
                .channel_types([ChannelType::GuildText]),
        )
        .option(BooleanBuilder::new("sans_vocaux", "Ne plus créer de vocal d'équipe"))
        .option(BooleanBuilder::new("sans_fils", "Ne plus créer de fil d'équipe"))
}

fn shown(channel: Option<&str>, unset: &str) -> String {
    channel.map_or_else(|| unset.to_owned(), |id| format!("<#{id}>"))
}

pub async fn config(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    let guild = guild_id.to_string();
    let mut settings = config::get(&ix.ctx.db, &guild).await?;
    let panel_channel = options.channel("salon").map(|id| id.to_string());
    let category = options.channel("categorie_vocaux").map(|id| id.to_string());
    let threads = options.channel("salon_fils").map(|id| id.to_string());
    let no_voice = options.boolean("sans_vocaux") == Some(true);
    let no_threads = options.boolean("sans_fils") == Some(true);
    let changing = panel_channel.is_some() || category.is_some() || threads.is_some() || no_voice || no_threads;
    if changing {
        if !ix.has_permission(Permissions::MANAGE_GUILD) {
            return ix.reply(Reply::ephemeral(MANAGE_GUILD_ONLY)).await;
        }
        if panel_channel.is_some() {
            settings.panel_channel_id = panel_channel.clone();
        }
        if category.is_some() || no_voice {
            settings.voice_category_id = if no_voice { None } else { category };
        }
        if threads.is_some() || no_threads {
            settings.thread_channel_id = if no_threads { None } else { threads };
        }
        config::set(&ix.ctx.db, &guild, &settings).await?;
    }
    let text = format!(
        "**Équipes**\nPanneau : {}\nVocaux d'équipe : {}\nFils d'équipe : {}{}",
        shown(settings.panel_channel_id.as_deref(), "aucun salon (`/config equipes salon:#…`)"),
        shown(settings.voice_category_id.as_deref(), "désactivés (`/config equipes categorie_vocaux:…`)"),
        shown(settings.thread_channel_id.as_deref(), "désactivés (`/config equipes salon_fils:#…`)"),
        if changing {
            "\nRéglages enregistrés ; ils valent pour les équipes créées ou modifiées désormais."
        } else {
            ""
        },
    );
    ix.reply(Reply::ephemeral(truncate(&text, 2000))).await?;
    if panel_channel.is_some() {
        crate::modules::panneaux::clan_changed(&ix.ctx, &guild).await;
    }
    Ok(())
}
