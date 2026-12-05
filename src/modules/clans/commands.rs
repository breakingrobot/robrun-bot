//! `/clan` : liste et fiche des clans adverses, ajout et modification d'une
//! fiche, statut, notes du staff, affrontements. Les réponses sont visibles de
//! la personne seule (notes sensibles) ; le site fait de même et retire en plus
//! notes et affrontements saisis.

use super::{
    CLASH_NOTE_MAX, NAME_MAX, NOTE_MAX, Outcome, Status, TAG_MAX, actions, actions::ClashInput, service, views,
};
use crate::{
    discord::{
        interaction::{GUILD_ONLY, Ix, Reply, choice},
        options::Options,
        site,
    },
    modules::{
        audit::{self, Action, Entry},
        permissions::{self, Perm},
    },
    util::format::{MESSAGE_LIMIT, truncate},
};
use anyhow::Result;
use twilight_model::application::{
    command::{Command, CommandType},
    interaction::InteractionContextType,
};
use twilight_util::builder::command::{BooleanBuilder, CommandBuilder, StringBuilder, SubCommandBuilder};

fn statuses() -> impl Iterator<Item = (String, String)> {
    Status::ALL.iter().map(|s| (s.label().to_owned(), s.code().to_owned()))
}

fn clan_option(description: &str) -> StringBuilder {
    StringBuilder::new("clan", description).required(true).autocomplete(true)
}

pub fn definition() -> Command {
    let outcomes = Outcome::ALL.iter().map(|o| (o.label().to_owned(), o.code().to_owned()));
    CommandBuilder::new("clan", "Clans adverses : statut, tag, notes du staff, affrontements", CommandType::ChatInput)
        .contexts([InteractionContextType::Guild])
        .option(
            SubCommandBuilder::new("liste", "Clans adverses par statut")
                .option(StringBuilder::new("statut", "N'afficher qu'un statut").choices(statuses())),
        )
        .option(
            SubCommandBuilder::new("voir", "Fiche d'un clan : statut, notes, derniers affrontements")
                .option(clan_option("Clan à afficher")),
        )
        .option(
            SubCommandBuilder::new("ajouter", "Ajoute un clan à la liste (Lieutenants)")
                .option(StringBuilder::new("nom", "Nom du clan").required(true).max_length(NAME_MAX as u16))
                .option(
                    StringBuilder::new("tag", "Tag du clan, sans crochets (ex. KRA)").max_length(TAG_MAX as u16 + 2),
                )
                .option(
                    StringBuilder::new("statut", "Statut (défaut : neutre ; Leads seulement pour les autres)")
                        .choices(statuses()),
                ),
        )
        .option(
            SubCommandBuilder::new("modifier", "Renomme un clan ou change son tag (Lieutenants)")
                .option(clan_option("Clan à modifier"))
                .option(StringBuilder::new("nom", "Nouveau nom").max_length(NAME_MAX as u16))
                .option(StringBuilder::new("tag", "Nouveau tag, sans crochets").max_length(TAG_MAX as u16 + 2))
                .option(BooleanBuilder::new("sans_tag", "Oui : retire le tag")),
        )
        .option(
            SubCommandBuilder::new("statut", "Change le statut d'un clan : allié, trêve, neutre, hostile (Leads)")
                .option(clan_option("Clan concerné"))
                .option(StringBuilder::new("statut", "Nouveau statut").required(true).choices(statuses())),
        )
        .option(
            SubCommandBuilder::new("note", "Écrit une note du staff sur un clan (Lieutenants)")
                .option(clan_option("Clan concerné"))
                .option(StringBuilder::new("texte", "Note").required(true).max_length(NOTE_MAX as u16)),
        )
        .option(
            SubCommandBuilder::new("affrontement", "Note un affrontement avec un clan (Lieutenants)")
                .option(clan_option("Clan affronté"))
                .option(StringBuilder::new("issue", "Issue pour nous").required(true).choices(outcomes))
                .option(StringBuilder::new("date", "Date JJ/MM/AAAA (défaut : maintenant)").max_length(10))
                .option(StringBuilder::new("heure", "Heure HH:MM (défaut : midi si la date est donnée)").max_length(5))
                .option(
                    StringBuilder::new("precision", "Précision (lieu, effectif…)").max_length(CLASH_NOTE_MAX as u16),
                ),
        )
        .option(
            SubCommandBuilder::new("supprimer", "Supprime la fiche d'un clan, ses notes et ses saisies (Leads)")
                .option(clan_option("Clan à supprimer"))
                .option(
                    BooleanBuilder::new("confirmer", "Oui : suppression définitive des notes et des saisies")
                        .required(true),
                ),
        )
        .build()
}

pub async fn handle(ix: &Ix, options: &Options) -> Result<()> {
    let text = |name: &str| options.string(name);
    let clan = || text("clan").unwrap_or_default();
    match options.sub() {
        "liste" => list(ix, text("statut").as_deref().and_then(Status::from_code)).await,
        "voir" => show(ix, &clan()).await,
        "ajouter" => {
            let status = text("statut").as_deref().and_then(Status::from_code).unwrap_or(Status::Neutre);
            create(ix, &text("nom").unwrap_or_default(), &text("tag").unwrap_or_default(), status).await
        }
        "modifier" => {
            let tag = if options.boolean("sans_tag") == Some(true) { Some(String::new()) } else { text("tag") };
            edit(ix, &clan(), text("nom").as_deref(), tag.as_deref()).await
        }
        "statut" => {
            let status = text("statut").as_deref().and_then(Status::from_code).unwrap_or(Status::Neutre);
            set_status(ix, &clan(), status).await
        }
        "note" => note(ix, &clan(), &text("texte").unwrap_or_default()).await,
        "affrontement" => {
            let outcome = text("issue").as_deref().and_then(Outcome::from_code).unwrap_or(Outcome::Nul);
            let (date, time, note) = (text("date"), text("heure"), text("precision"));
            let input = ClashInput { date: date.as_deref(), time: time.as_deref(), outcome, note: note.as_deref() };
            clash(ix, &clan(), input).await
        }
        "supprimer" => delete(ix, &clan(), options.boolean("confirmer") == Some(true)).await,
        _ => Ok(()),
    }
}

/// Clans du serveur, filtrés sur ce qui est tapé.
pub async fn autocomplete(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.autocomplete(Vec::new()).await;
    };
    if !permissions::can(ix, Perm::ClanVoir).await? {
        return ix.autocomplete(Vec::new()).await;
    }
    let typed = options.focused.as_ref().map(|(_, value)| value.to_lowercase()).unwrap_or_default();
    let choices = service::list(&ix.ctx.db, &guild_id.to_string())
        .await?
        .into_iter()
        .map(|clan| (format!("{} {}", clan.status().emoji(), clan.display()), clan.id))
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

/// Serveur de l'interaction, ou réponse « en serveur uniquement ».
async fn guild_of(ix: &Ix) -> Result<Option<String>> {
    match ix.guild_id() {
        Some(guild_id) => Ok(Some(guild_id.to_string())),
        None => ix.reply(Reply::ephemeral(GUILD_ONLY)).await.map(|()| None),
    }
}

/// Droit d'écrire et appartenance au clan : rien au nom de quelqu'un d'extérieur.
async fn may_write(ix: &Ix, perm: Perm) -> Result<bool> {
    Ok(permissions::require(ix, perm).await? && permissions::require_member(ix, ix.user_id(), &ix.username()).await?)
}

/// Clans par statut.
pub async fn list(ix: &Ix, only: Option<Status>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::ClanVoir).await? {
        return Ok(());
    }
    let summaries = actions::overview(&ix.ctx.db, &guild).await?;
    let reply = Reply::ephemeral(views::list_text(&summaries, only));
    let components = ix.guild_id().map(|id| site::row_for(&ix.ctx, id, site::Page::Clans)).unwrap_or_default();
    ix.reply(reply.with_components(components)).await
}

/// Fiche d'un clan.
pub async fn show(ix: &Ix, id: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::ClanVoir).await? {
        return Ok(());
    }
    let Some(detail) = actions::detail(&ix.ctx.db, &guild, id.trim()).await? else {
        return say(ix, format!("{} Vois la liste avec `/clan liste`.", actions::NO_CLAN)).await;
    };
    let reply = Reply::ephemeral(views::detail_text(&detail));
    let components = ix.guild_id().map(|id| site::row_for(&ix.ctx, id, site::Page::Clans)).unwrap_or_default();
    ix.reply(reply.with_components(components)).await
}

/// Ajoute un clan.
pub async fn create(ix: &Ix, name: &str, tag: &str, status: Status) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_write(ix, Perm::ClanGerer).await? {
        return Ok(());
    }
    let may_set_status = permissions::can(ix, Perm::ClanStatut).await?;
    let me = ix.user_id().to_string();
    let clan = match actions::create(&ix.ctx, &guild, (name, tag), status, &me, may_set_status).await? {
        Ok(clan) => clan,
        Err(message) => return say(ix, message).await,
    };
    audit::record(ix, Entry::new(Action::ClanCreate, None, views::journal_clan(&clan))).await;
    say(ix, format!("🏴 **{}** ajouté à la liste ({}).", clan.display(), clan.status().label().to_lowercase())).await
}

/// Renomme un clan ou change son tag ; ce qui n'est pas donné reste.
pub async fn edit(ix: &Ix, id: &str, name: Option<&str>, tag: Option<&str>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_write(ix, Perm::ClanGerer).await? {
        return Ok(());
    }
    let Some(current) = service::get(&ix.ctx.db, &guild, id.trim()).await? else {
        return say(ix, actions::NO_CLAN).await;
    };
    if name.is_none() && tag.is_none() {
        return say(ix, "Rien à changer : donne un `nom`, un `tag`, ou `sans_tag:Oui`.").await;
    }
    let name = name.unwrap_or(&current.name);
    let tag = tag.unwrap_or(current.tag.as_deref().unwrap_or_default());
    let me = ix.user_id().to_string();
    let (before, after) = match actions::edit(&ix.ctx, &guild, &current.id, (name, tag), &me).await? {
        Ok(done) => done,
        Err(message) => return say(ix, message).await,
    };
    audit::record(ix, Entry::new(Action::ClanEdit, None, views::journal_edit(&before, &after))).await;
    say(ix, format!("🏴 Fiche à jour : **{}**.", after.display())).await
}

/// Change le statut d'un clan.
pub async fn set_status(ix: &Ix, id: &str, status: Status) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_write(ix, Perm::ClanStatut).await? {
        return Ok(());
    }
    let me = ix.user_id().to_string();
    let (before, clan) = match actions::set_status(&ix.ctx, &guild, id.trim(), status, &me).await? {
        Ok(done) => done,
        Err(message) => return say(ix, message).await,
    };
    if before == status {
        return say(ix, format!("**{}** est déjà {}.", clan.display(), status.label().to_lowercase())).await;
    }
    audit::record(ix, Entry::new(Action::ClanStatus, None, views::journal_status(&clan, before))).await;
    say(ix, format!("{} **{}** : {} → {}.", status.emoji(), clan.display(), before.label(), status.label())).await
}

/// Écrit une note du staff.
pub async fn note(ix: &Ix, id: &str, body: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_write(ix, Perm::ClanGerer).await? {
        return Ok(());
    }
    let me = ix.user_id().to_string();
    let (clan, note) = match actions::add_note(&ix.ctx, &guild, id.trim(), body, &me).await? {
        Ok(done) => done,
        Err(message) => return say(ix, message).await,
    };
    audit::record(ix, Entry::new(Action::ClanNote, None, views::journal_note(&clan, &note))).await;
    say(ix, format!("📝 Note ajoutée sur **{}**.", clan.display())).await
}

/// Note un affrontement.
pub async fn clash(ix: &Ix, id: &str, input: ClashInput<'_>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_write(ix, Perm::ClanGerer).await? {
        return Ok(());
    }
    let me = ix.user_id().to_string();
    let (clan, clash) = match actions::add_clash(&ix.ctx, &guild, id.trim(), input, &me).await? {
        Ok(done) => done,
        Err(message) => return say(ix, message).await,
    };
    audit::record(ix, Entry::new(Action::ClanClash, None, views::journal_clash(&clan, &clash))).await;
    let outcome = clash.outcome();
    say(ix, format!("{} Affrontement noté contre **{}** : {}.", outcome.emoji(), clan.display(), outcome.label())).await
}

/// Supprime une fiche.
pub async fn delete(ix: &Ix, id: &str, confirmed: bool) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_write(ix, Perm::ClanStatut).await? {
        return Ok(());
    }
    // Irréversible : comme le site, on demande une confirmation explicite.
    if !confirmed {
        let Some(clan) = service::get(&ix.ctx.db, &guild, id.trim()).await? else {
            return say(ix, actions::NO_CLAN).await;
        };
        return say(
            ix,
            format!("Rien n'est supprimé : relance `/clan supprimer` avec `confirmer:Oui` pour effacer **{}**, ses notes et ses saisies.", clan.display()),
        )
        .await;
    }
    let clan = match actions::delete(&ix.ctx, &guild, id.trim()).await? {
        Ok(clan) => clan,
        Err(message) => return say(ix, message).await,
    };
    audit::record(ix, Entry::new(Action::ClanDelete, None, views::journal_clan(&clan))).await;
    say(ix, format!("🗑️ **{}** retiré de la liste, avec ses notes.", clan.display())).await
}
