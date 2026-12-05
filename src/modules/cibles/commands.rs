//! `/cible` : repérer une cible à partir de ses captures, lister les cibles,
//! changer un statut, voter, corriger une fiche, convertir en op. Les mêmes
//! actions passent par le panneau et les boutons de chaque fiche
//! (`interactions.rs`).

use super::{
    CLAN_MAX, COLONIES, DISTRICTS, Form, NAME_MAX, NOTES_MAX, PLOT_MAX, Status, Upload, actions, check_captures,
    config, parse_form, publish,
    service::{self, Cible},
    views,
};
use crate::{
    discord::{
        interaction::{GUILD_ONLY, Ix, MANAGE_GUILD_ONLY, Reply, choice},
        options::Options,
    },
    modules::{
        audit::{self, Action, Entry},
        ops,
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
    channel::{Attachment, ChannelType},
    guild::Permissions,
};
use twilight_util::builder::command::{
    AttachmentBuilder, ChannelBuilder, CommandBuilder, IntegerBuilder, StringBuilder, SubCommandBuilder,
};

/// Cibles montrées par `/cible liste` (le site montre tout).
const LISTED: usize = 20;

fn target_option() -> StringBuilder {
    StringBuilder::new("cible", "Cible visée").required(true).autocomplete(true)
}

pub fn definition() -> Command {
    let statuses = Status::ALL.iter().map(|s| (s.label().to_owned(), s.code().to_owned()));
    CommandBuilder::new(
        "cible",
        "Cibles de raid : bases adverses repérées, statut, intérêt, op",
        CommandType::ChatInput,
    )
    .contexts([InteractionContextType::Guild])
    .option(
        SubCommandBuilder::new("nouvelle", "Repère une cible à partir de tes captures")
            .option(AttachmentBuilder::new("capture", "Capture de la base (PNG, JPEG, WebP, GIF)").required(true))
            .option(
                StringBuilder::new("nom", "Nom de la cible (titre de la fiche)")
                    .required(true)
                    .max_length(NAME_MAX as u16),
            )
            .option(
                IntegerBuilder::new("district", "District (1 à 10)").required(true).min_value(1).max_value(DISTRICTS),
            )
            .option(
                IntegerBuilder::new("colonie", "Numéro de colonie (1 à 51)")
                    .required(true)
                    .min_value(1)
                    .max_value(COLONIES),
            )
            .option(StringBuilder::new("terrain", "Numéro de terrain, s'il est connu").max_length(PLOT_MAX as u16))
            .option(StringBuilder::new("clan", "Clan supposé (tag ou nom)").max_length(CLAN_MAX as u16))
            .option(StringBuilder::new("notes", "Défenses vues, accès, horaires").max_length(NOTES_MAX as u16))
            .option(
                StringBuilder::new("serveur", "Serveur de jeu, si plusieurs cycles sont en cours").autocomplete(true),
            )
            .option(AttachmentBuilder::new("capture2", "Deuxième capture"))
            .option(AttachmentBuilder::new("capture3", "Troisième capture"))
            .option(AttachmentBuilder::new("capture4", "Quatrième capture")),
    )
    .option(SubCommandBuilder::new("liste", "Cibles ouvertes des cycles en cours"))
    .option(
        SubCommandBuilder::new("statut", "Change le statut d'une cible")
            .option(target_option())
            .option(StringBuilder::new("statut", "Nouveau statut").required(true).choices(statuses)),
    )
    .option(SubCommandBuilder::new("interet", "Ajoute ou retire ton intérêt pour une cible").option(target_option()))
    .option(
        SubCommandBuilder::new("modifier", "Corrige une fiche (seules les options données changent)")
            .option(target_option())
            .option(StringBuilder::new("nom", "Nom de la cible").max_length(NAME_MAX as u16))
            .option(IntegerBuilder::new("district", "District (1 à 10)").min_value(1).max_value(DISTRICTS))
            .option(IntegerBuilder::new("colonie", "Colonie (1 à 51)").min_value(1).max_value(COLONIES))
            .option(StringBuilder::new("terrain", "Numéro de terrain").max_length(PLOT_MAX as u16))
            .option(StringBuilder::new("clan", "Clan supposé").max_length(CLAN_MAX as u16))
            .option(StringBuilder::new("notes", "Notes").max_length(NOTES_MAX as u16)),
    )
    .option(
        SubCommandBuilder::new("op", "Lance une op de raid sur une cible")
            .option(target_option())
            .option(StringBuilder::new("heure", "Heure du raid, HH:MM (heure de Paris)").required(true))
            .option(StringBuilder::new("date", "Date JJ/MM/AAAA (défaut : aujourd'hui)")),
    )
    .build()
}

pub async fn handle(ix: &Ix, options: &Options) -> Result<()> {
    let text = |name: &str| options.string(name).unwrap_or_default();
    match options.sub() {
        "nouvelle" => {
            let uploads: Vec<Attachment> =
                ["capture", "capture2", "capture3", "capture4"].iter().filter_map(|n| options.attachment(n)).collect();
            let (name, plot, clan, notes) = (text("nom"), text("terrain"), text("clan"), text("notes"));
            let form = Form {
                name: &name,
                district: options.integer("district"),
                colony: options.integer("colonie"),
                plot: &plot,
                clan: &clan,
                notes: &notes,
            };
            create(ix, options.string("serveur").as_deref(), &form, uploads).await
        }
        "liste" => list(ix).await,
        "statut" => match Status::from_code(&text("statut")) {
            Some(status) => set_status(ix, &text("cible"), status).await,
            None => say(ix, "Choisis un statut dans la liste.").await,
        },
        "interet" => vote(ix, &text("cible")).await,
        "modifier" => {
            let Some(guild) = guild_of(ix).await? else { return Ok(()) };
            let Some(cible) = service::get(&ix.ctx.db, &guild, text("cible").trim()).await? else {
                return say(ix, actions::NO_CIBLE).await;
            };
            let keep = |name: &str, old: &Option<String>| options.string(name).or_else(|| old.clone());
            let (name, plot, clan, notes) = (
                options.string("nom").unwrap_or_else(|| cible.name.clone()),
                keep("terrain", &cible.plot).unwrap_or_default(),
                keep("clan", &cible.clan).unwrap_or_default(),
                keep("notes", &cible.notes).unwrap_or_default(),
            );
            let form = Form {
                name: &name,
                district: options.integer("district").or(Some(cible.district)),
                colony: options.integer("colonie").or(Some(cible.colony)),
                plot: &plot,
                clan: &clan,
                notes: &notes,
            };
            update(ix, &cible.id, &form).await
        }
        "op" => {
            let date = options.string("date");
            convert(ix, &text("cible"), date.as_deref(), &text("heure")).await
        }
        _ => Ok(()),
    }
}

/// Cibles ouvertes (`cible`) et serveurs de jeu en cours (`serveur`).
pub async fn autocomplete(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.autocomplete(Vec::new()).await;
    };
    if !permissions::can(ix, Perm::CibleVoir).await? {
        return ix.autocomplete(Vec::new()).await;
    }
    let guild = guild_id.to_string();
    let typed = options.focused.as_ref().map(|(_, value)| value.to_lowercase()).unwrap_or_default();
    let labelled: Vec<(String, String)> = match options.focused.as_ref().map(|(name, _)| name.as_str()) {
        Some("serveur") => cycle_choices(ix, &guild).await?.into_iter().map(|(id, label)| (label, id)).collect(),
        _ => service::list(&ix.ctx.db, &guild, 100)
            .await?
            .into_iter()
            .filter(|entry| entry.cible.is_open())
            .map(|entry| (label(&entry.cible), entry.cible.id))
            .collect(),
    };
    let choices = labelled
        .into_iter()
        .filter(|(label, _)| label.to_lowercase().contains(&typed))
        .take(25)
        .map(|(label, id)| choice(&truncate(&label, 100), id))
        .collect();
    ix.autocomplete(choices).await
}

/// Cycles en cours : identifiant, « EU-0 1810 · Burning Peak ».
pub async fn cycle_choices(ix: &Ix, guild: &str) -> Result<Vec<(String, String)>> {
    Ok(crate::modules::cycle::service::active(&ix.ctx.db, guild)
        .await?
        .into_iter()
        .map(|c| {
            let label =
                c.server_name.as_ref().map_or_else(|| c.server_id.clone(), |n| format!("{} · {n}", c.server_id));
            (c.id, label)
        })
        .collect())
}

/// Libellé d'une cible hors Markdown : « 🔎 Entrepôt — District 3 · colonie 12 ».
pub fn label(cible: &Cible) -> String {
    format!("{} {} — {}", cible.status().emoji(), cible.name, cible.place())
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

/// Droit de voir les cibles et appartenance au clan : rien au nom de quelqu'un d'extérieur.
pub async fn may_act(ix: &Ix) -> Result<bool> {
    Ok(permissions::require(ix, Perm::CibleVoir).await?
        && permissions::require_member(ix, ix.user_id(), &ix.username()).await?)
}

/// Vérifie puis télécharge les captures envoyées sur Discord.
async fn fetch_captures(uploads: &[Attachment]) -> Result<Result<Vec<(&'static str, Vec<u8>)>, String>> {
    let described: Vec<Upload> = uploads
        .iter()
        .map(|a| Upload { file_name: a.filename.clone(), content_type: a.content_type.clone(), size: a.size })
        .collect();
    let kinds = match check_captures(&described) {
        Ok(kinds) => kinds,
        Err(message) => return Ok(Err(message)),
    };
    let mut captures = Vec::with_capacity(kinds.len());
    for (upload, kind) in uploads.iter().zip(kinds) {
        match publish::download(&upload.url).await {
            Ok(data) => captures.push((kind, data)),
            Err(error) => {
                tracing::warn!(?error, file = %upload.filename, "capture de cible : téléchargement impossible");
                return Ok(Err(format!("Impossible de récupérer « {} » : renvoie-la.", upload.filename)));
            }
        }
    }
    Ok(Ok(captures))
}

/// Repère une cible : saisie et captures vérifiées, fiche ouverte dans le forum.
pub async fn create(ix: &Ix, cycle: Option<&str>, form: &Form<'_>, uploads: Vec<Attachment>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_act(ix).await? {
        return Ok(());
    }
    let details = match parse_form(form) {
        Ok(details) => details,
        Err(message) => return say(ix, message).await,
    };
    ix.defer(true).await?;
    let captures = match fetch_captures(&uploads).await? {
        Ok(captures) => captures,
        Err(message) => return say(ix, message).await,
    };
    let me = ix.user_id().to_string();
    let (cible, posted) = match actions::create(&ix.ctx, &guild, cycle, &details, &captures, &me).await? {
        Ok(created) => created,
        Err(message) => return say(ix, message).await,
    };
    audit::record(ix, Entry::new(Action::CibleCreate, None, views::journal(&cible))).await;
    let mut text = format!("🎯 Cible repérée : **{}** ({}).", cible.name, cible.place());
    match (posted, publish::link(&cible)) {
        (true, Some(link)) => {
            text.push_str(&format!("\nFiche : {link} — ajoute le clan et tes notes depuis la fiche."))
        }
        _ => text.push_str("\nAucun forum de cibles n'est réglé : un admin le règle avec `/config cibles forum:#…`."),
    }
    say(ix, text).await
}

/// Cibles ouvertes, les plus soutenues d'abord.
pub async fn list(ix: &Ix) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::CibleVoir).await? {
        return Ok(());
    }
    let open: Vec<_> =
        service::list(&ix.ctx.db, &guild, 100).await?.into_iter().filter(|e| e.cible.is_open()).collect();
    let mut lines = vec!["🎯 **Cibles ouvertes**".to_owned()];
    if open.is_empty() {
        lines.push(
            "Aucune cible ouverte : « Nouvelle cible » sur le panneau du forum, ou `/cible nouvelle`.".to_owned(),
        );
    }
    for entry in open.iter().take(LISTED) {
        let name = match publish::link(&entry.cible) {
            Some(link) => format!("[{}]({link})", entry.cible.name),
            None => entry.cible.name.clone(),
        };
        let status = entry.cible.status();
        lines.push(format!("• {} **{name}** — {} · 👍 {}", status.emoji(), entry.cible.place(), entry.votes));
    }
    if open.len() > LISTED {
        lines.push(format!("… et {} autre(s) sur le site.", open.len() - LISTED));
    }
    say(ix, lines.join("\n")).await
}

/// Corrige une fiche (auteur ou `cible.gerer`).
pub async fn update(ix: &Ix, id: &str, form: &Form<'_>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_act(ix).await? {
        return Ok(());
    }
    let details = match parse_form(form) {
        Ok(details) => details,
        Err(message) => return say(ix, message).await,
    };
    ix.defer(true).await?;
    let manager = permissions::can(ix, Perm::CibleGerer).await?;
    let me = ix.user_id().to_string();
    let cible = match actions::update(&ix.ctx, &guild, id.trim(), &details, &me, manager).await? {
        Ok(cible) => cible,
        Err(message) => return say(ix, message).await,
    };
    audit::record(ix, Entry::new(Action::CibleUpdate, None, views::journal(&cible))).await;
    say(ix, format!("✏️ Fiche à jour : **{}** ({}).", cible.name, cible.place())).await
}

/// Change le statut d'une cible (auteur ou `cible.gerer`).
pub async fn set_status(ix: &Ix, id: &str, status: Status) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_act(ix).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    let manager = permissions::can(ix, Perm::CibleGerer).await?;
    let me = ix.user_id().to_string();
    match actions::set_status(&ix.ctx, &guild, id.trim(), status, &me, manager).await? {
        Ok(Some(cible)) => {
            audit::record(ix, Entry::new(Action::CibleStatus, None, views::journal_status(&cible))).await;
            say(ix, format!("{} **{}** : {}.", status.emoji(), cible.name, status.label().to_lowercase())).await
        }
        Ok(None) => say(ix, format!("La cible est déjà « {} ».", status.label())).await,
        Err(message) => say(ix, message).await,
    }
}

/// Ajoute ou retire l'intérêt de la personne.
pub async fn vote(ix: &Ix, id: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_act(ix).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    match actions::vote(&ix.ctx, &guild, id.trim(), &ix.user_id().to_string(), None).await? {
        Ok(true) => say(ix, "👍 Intérêt noté : le staff voit les cibles les plus demandées.").await,
        Ok(false) => say(ix, "Intérêt retiré.").await,
        Err(message) => say(ix, message).await,
    }
}

/// Convertit une cible en op de raid (`op.creer`).
pub async fn convert(ix: &Ix, id: &str, date: Option<&str>, time: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !(may_act(ix).await? && permissions::require(ix, Perm::OpCreer).await?) {
        return Ok(());
    }
    ix.defer(true).await?;
    let me = ix.user_id().to_string();
    let converted = match actions::convert(&ix.ctx, &guild, id.trim(), (date, time), &me).await? {
        Ok(converted) => converted,
        Err(message) => return say(ix, message).await,
    };
    let op = &converted.created.op;
    audit::record(ix, Entry::new(Action::OpCreate, None, ops::views::journal_created(op))).await;
    audit::record(ix, Entry::new(Action::CibleOp, None, views::journal(&converted.cible))).await;
    let at = op.starts_at.unix();
    let mut text = format!("📅 Op créée sur **{}** : <t:{at}:F> (<t:{at}:R>).", converted.cible.name);
    let link = ops::publish::link(&ix.ctx, op).await?;
    text.push_str(&ops::views::publication_note(converted.created.published, link.as_deref()));
    say(ix, text).await
}

/// `/config cibles`.
pub fn config_subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new("cibles", "Cibles de raid : salon forum des fiches (sans option : affiche)").option(
        ChannelBuilder::new("forum", "Forum où chaque cible a sa fiche").channel_types([ChannelType::GuildForum]),
    )
}

pub async fn config(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    let settings = match options.channel("forum") {
        None => config::get(&ix.ctx.db, &guild).await?,
        Some(forum) => {
            if !ix.has_permission(Permissions::MANAGE_GUILD) {
                return ix.reply(Reply::ephemeral(MANAGE_GUILD_ONLY)).await;
            }
            let settings = config::set_forum(&ix.ctx.db, &guild, &forum.to_string(), DbTime::now()).await?;
            publish::refresh_panel(&ix.ctx, &guild).await;
            settings
        }
    };
    let forum =
        settings.forum_id.map_or_else(|| "aucun (`/config cibles forum:#…`)".to_owned(), |id| format!("<#{id}>"));
    ix.reply(Reply::ephemeral(format!("Forum des cibles : {forum}"))).await
}
