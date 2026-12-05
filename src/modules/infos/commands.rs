//! `/infos` (modifier un panneau, ouvrir ou fermer le recrutement, voir les
//! acceptations, republier) et `/config infos` (salons, rôle d'acceptation).

use super::{
    Kind, Texts, publish,
    service::{self, Panel},
    views,
};
use crate::{
    discord::{
        interaction::{GUILD_ONLY, Ix, MANAGE_GUILD_ONLY, Reply},
        messages,
        options::Options,
        site,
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
    BooleanBuilder, ChannelBuilder, CommandBuilder, RoleBuilder, StringBuilder, SubCommandBuilder,
};

/// Acceptations listées par `/infos acceptations`.
const LIST_LIMIT: i64 = 25;

fn kinds() -> impl Iterator<Item = (String, String)> {
    Kind::ALL.iter().map(|k| (k.label().to_owned(), k.code().to_owned()))
}

pub fn definition() -> Command {
    CommandBuilder::new("infos", "Panneaux d'information : règlement, aide, recrutement", CommandType::ChatInput)
        .contexts([InteractionContextType::Guild])
        .option(
            SubCommandBuilder::new("modifier", "Modifie le titre, le texte ou l'image d'un panneau (formulaire)")
                .option(StringBuilder::new("panneau", "Panneau à modifier").required(true).choices(kinds())),
        )
        .option(
            SubCommandBuilder::new("recrutement", "Ouvre ou ferme le recrutement").option(
                StringBuilder::new("etat", "Nouvel état")
                    .required(true)
                    .choices([("Ouvert", "ouvert"), ("Fermé", "ferme")]),
            ),
        )
        .option(SubCommandBuilder::new("acceptations", "Qui a accepté le règlement, les plus récents d'abord"))
        .option(SubCommandBuilder::new("publier", "Republie les panneaux dans leurs salons"))
        .build()
}

pub async fn handle(ix: &Ix, options: &Options) -> Result<()> {
    match options.sub() {
        "modifier" => {
            let Some(kind) = options.string("panneau").as_deref().and_then(Kind::from_code) else {
                return Ok(());
            };
            open_editor(ix, kind).await
        }
        "recrutement" => set_open(ix, options.string("etat").as_deref() == Some("ouvert")).await,
        "acceptations" => acceptances(ix).await,
        "publier" => republish(ix).await,
        _ => Ok(()),
    }
}

/// Réponse éphémère, en tenant compte d'une réponse différée ; avec le lien vers le site.
async fn say(ix: &Ix, text: impl Into<String>) -> Result<()> {
    let mut reply = Reply::ephemeral(truncate(&text.into(), MESSAGE_LIMIT));
    if let Some(guild_id) = ix.guild_id() {
        reply = reply.with_components(site::row_for(&ix.ctx, guild_id, site::Page::Infos));
    }
    if ix.answered() { ix.edit(reply).await } else { ix.reply(reply).await }
}

/// Serveur de l'interaction, ou réponse « en serveur uniquement ».
async fn guild_of(ix: &Ix) -> Result<Option<String>> {
    match ix.guild_id() {
        Some(guild_id) => Ok(Some(guild_id.to_string())),
        None => ix.reply(Reply::ephemeral(GUILD_ONLY)).await.map(|()| None),
    }
}

/// Droit `infos.regler` et appartenance au clan : rien au nom de quelqu'un d'extérieur.
pub async fn may_edit(ix: &Ix) -> Result<bool> {
    Ok(permissions::require(ix, Perm::InfosRegler).await?
        && permissions::require_member(ix, ix.user_id(), &ix.username()).await?)
}

/// Formulaire de modification, prérempli avec les textes actuels.
pub async fn open_editor(ix: &Ix, kind: Kind) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_edit(ix).await? {
        return Ok(());
    }
    let panel = service::get(&ix.ctx.db, &guild, kind).await?;
    let (custom_id, title, fields) = views::edit_modal(kind, &panel.texts());
    ix.modal(custom_id, title, fields).await
}

/// Enregistre des textes déjà vérifiés (formulaire) : journal, panneau et site à jour.
pub async fn save(ix: &Ix, kind: Kind, texts: Texts) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_edit(ix).await? {
        return Ok(());
    }
    store(ix, &guild, kind, texts).await
}

/// Écriture, droits déjà vérifiés.
async fn store(ix: &Ix, guild: &str, kind: Kind, texts: Texts) -> Result<()> {
    ix.defer(true).await?;
    let texts = texts.without_defaults(kind);
    let by = ix.user_id().to_string();
    let panel = service::save_texts(&ix.ctx.db, guild, kind, &texts, &by, DbTime::now()).await?;
    audit::record(ix, Entry::new(Action::InfosTextes, None, views::journal(kind, &texts))).await;
    publish::refresh(&ix.ctx, guild).await;
    say(ix, format!("✅ Panneau « {} » enregistré.{}", kind.label(), where_published(&panel))).await
}

/// Où le panneau paraît, ou comment le publier.
fn where_published(panel: &Panel) -> String {
    match &panel.channel_id {
        Some(channel) => format!(" Il est à jour dans <#{channel}>."),
        None => format!(" Pas encore publié : `{}`.", super::config::channel_fix(panel.kind)),
    }
}

async fn set_open(ix: &Ix, open: bool) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_edit(ix).await? {
        return Ok(());
    }
    let current = service::get(&ix.ctx.db, &guild, Kind::Recrutement).await?;
    if current.open == open {
        let state = if open { "déjà ouvert" } else { "déjà fermé" };
        return say(ix, format!("Le recrutement est {state}.")).await;
    }
    store(ix, &guild, Kind::Recrutement, Texts { open, ..current.texts() }).await
}

async fn acceptances(ix: &Ix) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::InfosRegler).await? {
        return Ok(());
    }
    let (total, recent) = service::acceptances(&ix.ctx.db, &guild, LIST_LIMIT).await?;
    if total == 0 {
        return say(ix, "Personne n'a encore cliqué sur « J'accepte » sous le règlement.").await;
    }
    // Mentions en texte, dans une réponse éphémère : personne n'est pingué.
    let lines: Vec<String> =
        recent.iter().map(|a| format!("• <@{}> — <t:{}:R>", a.user_id, a.accepted_at.unix())).collect();
    let text = format!(
        "**{total} acceptation(s) du règlement**, les plus récentes d'abord :\n{}",
        bounded_lines(&lines, MESSAGE_LIMIT - 200, |n| format!("… et {n} autre(s)"))
    );
    say(ix, text).await
}

async fn republish(ix: &Ix) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::InfosRegler).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    publish::refresh(&ix.ctx, &guild).await;
    let panels = service::all(&ix.ctx.db, &guild).await?;
    let lines: Vec<String> = panels
        .iter()
        .map(|p| match &p.channel_id {
            Some(channel) => format!("• {} : <#{channel}>", p.kind.label()),
            None => format!("• {} : pas de salon (`{}`)", p.kind.label(), super::config::channel_fix(p.kind)),
        })
        .collect();
    say(ix, format!("🔁 Panneaux republiés :\n{}", lines.join("\n"))).await
}

/// `/config infos` (descriptions brèves : `/config` approche la limite de 4000 caractères).
pub fn config_subcommand() -> SubCommandBuilder {
    let channel = |name: &str| {
        ChannelBuilder::new(name, "Salon").channel_types([ChannelType::GuildText, ChannelType::GuildAnnouncement])
    };
    SubCommandBuilder::new("infos", "Panneaux d'information")
        .option(channel("reglement"))
        .option(channel("aide"))
        .option(channel("recrutement"))
        .option(RoleBuilder::new("role_acceptation", "Rôle de « J'accepte »"))
        .option(BooleanBuilder::new("sans_role", "Aucun rôle"))
}

pub async fn config(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    let channels: Vec<(Kind, String)> = Kind::ALL
        .into_iter()
        .filter_map(|kind| options.channel(kind.code()).map(|channel| (kind, channel.to_string())))
        .collect();
    let role = options.role("role_acceptation");
    let clear = options.boolean("sans_role") == Some(true);
    let mut notes = Vec::new();
    if !channels.is_empty() || role.is_some() || clear {
        if !ix.has_permission(Permissions::MANAGE_GUILD) {
            return ix.reply(Reply::ephemeral(MANAGE_GUILD_ONLY)).await;
        }
        if role.is_some() && clear {
            return ix.reply(Reply::ephemeral("Choisis : `role_acceptation` ou `sans_role`, pas les deux.")).await;
        }
        if let (Some(role), Some(guild_id)) = (role, ix.guild_id())
            && let Some(refusal) = super::config::role_refusal(&ix.ctx, guild_id, &role.to_string()).await?
        {
            return ix.reply(Reply::ephemeral(refusal)).await;
        }
        ix.defer(true).await?;
        let now = DbTime::now();
        for (kind, channel) in &channels {
            let before = service::get(&ix.ctx.db, &guild, *kind).await?;
            service::set_channel(&ix.ctx.db, &guild, *kind, channel, now).await?;
            // Panneau déplacé : l'ancien message disparaît (sinon deux règlements cohabitent).
            if before.channel_id.as_deref() != Some(channel.as_str())
                && let (Some(old_channel), Some(old_message)) = (
                    before.channel_id.as_deref().and_then(messages::parse_id),
                    before.message_id.as_deref().and_then(messages::parse_id),
                )
            {
                messages::delete_quietly(&ix.ctx, old_channel, old_message).await;
            }
        }
        if let Some(role) = role {
            service::set_accept_role(&ix.ctx.db, &guild, Some(&role.to_string()), now).await?;
            notes.push(
                "⚠️ Place le rôle du bot au-dessus de ce rôle (Paramètres du serveur → Rôles), avec « Gérer les \
                 rôles » : sinon « J'accepte » ne pourra pas le poser."
                    .to_owned(),
            );
        } else if clear {
            service::set_accept_role(&ix.ctx.db, &guild, None, now).await?;
        }
        publish::refresh(&ix.ctx, &guild).await;
    }
    let panels = service::all(&ix.ctx.db, &guild).await?;
    let accept_role = service::accept_role(&ix.ctx.db, &guild).await?;
    let mut lines: Vec<String> = panels
        .iter()
        .map(|p| {
            let channel = p
                .channel_id
                .as_ref()
                .map_or_else(|| format!("aucun (`{}`)", super::config::channel_fix(p.kind)), |id| format!("<#{id}>"));
            format!("{} : {channel}", p.kind.label())
        })
        .collect();
    lines.push(format!(
        "Rôle d'acceptation : {}",
        accept_role.map_or("aucun (`/config infos role_acceptation:@…`)".to_owned(), |id| { format!("<@&{id}>") })
    ));
    lines.extend(notes);
    lines.push("Textes : `/infos modifier` ou la page « Panneaux d'information » du site.".to_owned());
    say(ix, lines.join("\n")).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_infos_stays_short_because_config_nears_the_discord_limit() {
        let alone = CommandBuilder::new("x", "x", CommandType::ChatInput).option(config_subcommand()).build();
        let characters = twilight_validate::command::command_characters(&alone) - 2;
        assert!(characters <= 130, "/config infos : {characters} caractères");
    }
}
