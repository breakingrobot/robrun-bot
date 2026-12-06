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
        rights::Problem,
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
    let problems = publish::refresh(&ix.ctx, guild).await;
    say(ix, saved_reply(&panel, &problems)).await
}

/// Où le panneau paraît, ou comment le publier.
fn where_published(panel: &Panel) -> String {
    match &panel.channel_id {
        Some(channel) => format!(" Il est à jour dans <#{channel}>."),
        None => format!(" Pas encore publié : `{}`.", super::config::channel_fix(panel.kind)),
    }
}

/// État d'un panneau bloqué, dans une réponse.
fn blocked_state(problem: &Problem) -> &'static str {
    if problem.update { "pas à jour" } else { "non publié" }
}

/// Après un panneau bloqué : comment le publier une fois le problème corrigé.
const RETRY: &str = "Une fois corrigé : `/infos publier`.";

/// Réponse à un enregistrement : où le panneau paraît, ou pourquoi il n'a pas
/// pu être publié (le texte est enregistré quand même) ; puis les autres
/// panneaux en échec.
fn saved_reply(panel: &Panel, problems: &[(Kind, Problem)]) -> String {
    let label = panel.kind.label();
    let mut text = match problems.iter().find(|(kind, _)| *kind == panel.kind) {
        Some((_, problem)) => format!(
            "⚠️ Panneau « {label} » enregistré, mais {} sur Discord. {}",
            blocked_state(problem),
            problem.for_discord()
        ),
        None => format!("✅ Panneau « {label} » enregistré.{}", where_published(panel)),
    };
    for (_, problem) in problems.iter().filter(|(kind, _)| *kind != panel.kind) {
        text.push_str(&format!("\n⚠️ {}", problem.for_discord()));
    }
    if !problems.is_empty() {
        text.push_str(&format!("\n{RETRY}"));
    }
    text
}

/// Liste des panneaux après une republication : salon de chacun, ou ce qui l'empêche de paraître.
fn panels_reply(panels: &[Panel], problems: &[(Kind, Problem)]) -> String {
    let lines: Vec<String> = panels
        .iter()
        .map(|p| {
            let problem = problems.iter().find(|(kind, _)| *kind == p.kind).map(|(_, problem)| problem);
            match (&p.channel_id, problem) {
                (Some(_), Some(problem)) => {
                    format!("• {} : ⚠️ {}. {}", p.kind.label(), blocked_state(problem), problem.for_discord())
                }
                (Some(channel), None) => format!("• {} : <#{channel}>", p.kind.label()),
                (None, _) => format!("• {} : pas de salon (`{}`)", p.kind.label(), super::config::channel_fix(p.kind)),
            }
        })
        .collect();
    let head = if problems.is_empty() { "🔁 Panneaux republiés :" } else { "⚠️ Republication incomplète :" };
    format!("{head}\n{}", lines.join("\n"))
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
    let problems = publish::refresh(&ix.ctx, &guild).await;
    let panels = service::all(&ix.ctx.db, &guild).await?;
    say(ix, panels_reply(&panels, &problems)).await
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
    let mut refused = None;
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
        refused = Some(publish::refresh(&ix.ctx, &guild).await);
    }
    let panels = service::all(&ix.ctx.db, &guild).await?;
    // Sans changement, rien n'est republié : les droits du bot sont lus dans le cache.
    let problems = refused.unwrap_or_else(|| {
        panels.iter().filter_map(|p| publish::problem(&ix.ctx, p).map(|problem| (p.kind, problem))).collect()
    });
    if !problems.is_empty() {
        notes.extend(problems.iter().map(|(_, problem)| format!("⚠️ {}", problem.for_discord())));
        notes.push(RETRY.to_owned());
    }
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
    use crate::discord::rights::{Blocked, Channel};

    #[test]
    fn config_infos_stays_short_because_config_nears_the_discord_limit() {
        let alone = CommandBuilder::new("x", "x", CommandType::ChatInput).option(config_subcommand()).build();
        let characters = twilight_validate::command::command_characters(&alone) - 2;
        assert!(characters <= 130, "/config infos : {characters} caractères");
    }

    fn panel(kind: Kind, channel: Option<&str>) -> Panel {
        Panel {
            kind,
            channel_id: channel.map(str::to_owned),
            message_id: None,
            title: None,
            body: None,
            image_url: None,
            footer: None,
            open: true,
            updated_by: None,
            updated_at: None,
        }
    }

    fn missing(kind: Kind, update: bool) -> Problem {
        Problem {
            what: kind.what(),
            channel: Channel { id: "55".into(), name: Some("règlement".into()) },
            update,
            blocked: Blocked::Missing(vec!["Envoyer des messages"]),
        }
    }

    #[test]
    fn a_panel_that_could_not_be_published_is_not_answered_with_a_bare_check_mark() {
        // Bug du 6 décembre 2026 : « ✅ » alors que le règlement n'avait pas été publié.
        let refused = missing(Kind::Reglement, false);
        let rules = panel(Kind::Reglement, Some("55"));
        let reply = saved_reply(&rules, &[(Kind::Reglement, refused.clone())]);
        assert_eq!(
            reply,
            "⚠️ Panneau « Règlement » enregistré, mais non publié sur Discord. Je ne peux pas publier le panneau \
             Règlement dans <#55> : il me manque « Envoyer des messages ». Donne ce droit à mon rôle dans le salon ou \
             sa catégorie.\nUne fois corrigé : `/infos publier`."
        );
        assert_eq!(saved_reply(&rules, &[]), "✅ Panneau « Règlement » enregistré. Il est à jour dans <#55>.");
        // Déjà publié : le panneau reste, mais n'est plus à jour.
        let stale = saved_reply(&rules, &[(Kind::Reglement, missing(Kind::Reglement, true))]);
        assert!(stale.contains("mais pas à jour sur Discord. Je ne peux pas mettre à jour"), "{stale}");
        // Un autre panneau en échec est signalé aussi.
        let help = saved_reply(&panel(Kind::Aide, Some("56")), &[(Kind::Reglement, refused.clone())]);
        assert!(help.starts_with("✅ Panneau « Besoin d'aide » enregistré."), "{help}");
        assert!(help.contains(&refused.for_discord()), "{help}");
    }

    #[test]
    fn the_republication_lists_the_panels_left_unpublished() {
        let panels =
            [panel(Kind::Reglement, Some("55")), panel(Kind::Aide, Some("56")), panel(Kind::Recrutement, None)];
        let all = panels_reply(&panels, &[]);
        assert!(all.starts_with("🔁 Panneaux republiés :\n• Règlement : <#55>"), "{all}");
        let partial = panels_reply(&panels, &[(Kind::Reglement, missing(Kind::Reglement, false))]);
        assert!(partial.starts_with("⚠️ Republication incomplète :"), "{partial}");
        assert!(partial.contains("• Règlement : ⚠️ non publié. Je ne peux pas publier"), "{partial}");
        assert!(partial.contains("• Besoin d'aide : <#56>") && partial.contains("pas de salon"), "{partial}");
    }
}
