//! `/op` : créer, clore ou annuler une op, lister les ops ouvertes, déclarer
//! ses absences. Les mêmes actions passent par le panneau et les boutons de
//! chaque op (`interactions.rs`).

use super::{
    Kind, Outcome, Status,
    actions::{self, NOTE_MAX, OpForm, REASON_MAX, TITLE_MAX},
    config, publish,
    service::{self, Op},
    views,
};
use crate::{
    discord::{
        interaction::{GUILD_ONLY, Ix, MANAGE_GUILD_ONLY, Reply, choice},
        options::Options,
    },
    modules::{
        audit::{self, Action, Entry},
        cycle::{panel::server_label, service as cycles},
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
    BooleanBuilder, ChannelBuilder, CommandBuilder, IntegerBuilder, StringBuilder, SubCommandBuilder,
};

pub fn definition() -> Command {
    let op = |description: &str| StringBuilder::new("op", description).required(true).autocomplete(true).max_length(40);
    let kinds = Kind::ALL.iter().map(|kind| (kind.label().to_owned(), kind.code().to_owned()));
    CommandBuilder::new("op", "Ops du clan : conflits, braquages, raids, défenses", CommandType::ChatInput)
        .contexts([InteractionContextType::Guild])
        .option(
            SubCommandBuilder::new("creer", "Crée une op (pour un conflit, l'heure est celle du combat)")
                .option(StringBuilder::new("type", "Type d'op").required(true).choices(kinds))
                .option(
                    StringBuilder::new("heure", "Heure de Paris, HH:MM (conflit : heure du combat)")
                        .required(true)
                        .max_length(5),
                )
                .option(StringBuilder::new("date", "JJ/MM/AAAA (défaut : aujourd'hui)").max_length(10))
                .option(StringBuilder::new("titre", "Titre de l'op (défaut : son type)").max_length(TITLE_MAX as u16))
                .option(
                    IntegerBuilder::new("effectif", "Joueurs visés (commerce : 3, 6 ou 12)").min_value(1).max_value(30),
                )
                .option(
                    StringBuilder::new("serveur", "Serveur de jeu (s'il y en a plusieurs en cours)")
                        .autocomplete(true)
                        .max_length(30),
                ),
        )
        .option(
            SubCommandBuilder::new("clore", "Clôt une op avec son résultat")
                .option(op("Op à clore"))
                .option(
                    StringBuilder::new("issue", "Résultat de l'op")
                        .required(true)
                        .choices([("Réussie", Outcome::Reussie.code()), ("Échouée", Outcome::Echouee.code())]),
                )
                .option(StringBuilder::new("note", "Précision : butin, adversaire…").max_length(NOTE_MAX as u16)),
        )
        .option(SubCommandBuilder::new("annuler", "Annule une op").option(op("Op à annuler")))
        .option(SubCommandBuilder::new("liste", "Ops prévues ou en cours, avec ta réponse"))
        .option(
            SubCommandBuilder::new("absence", "Déclare une absence : chaque op de la période te compte absent")
                .option(StringBuilder::new("du", "Premier jour, JJ/MM/AAAA").required(true).max_length(10))
                .option(StringBuilder::new("au", "Dernier jour, JJ/MM/AAAA (défaut : le même)").max_length(10))
                .option(
                    StringBuilder::new("motif", "Motif (facultatif, visible des lieutenants)")
                        .max_length(REASON_MAX as u16),
                ),
        )
        .option(SubCommandBuilder::new("absences", "Tes absences déclarées, pour en retirer une"))
        .build()
}

pub async fn handle(ix: &Ix, options: &Options) -> Result<()> {
    let text = |name: &str| options.string(name);
    match options.sub() {
        "creer" => {
            let form = OpForm {
                kind: text("type").as_deref().and_then(Kind::from_code),
                title: text("titre"),
                date: text("date"),
                time: text("heure").unwrap_or_default(),
                size: options.integer("effectif"),
                cycle: text("serveur"),
            };
            create(ix, &form).await
        }
        "clore" => {
            let outcome = text("issue").as_deref().and_then(Outcome::from_code).unwrap_or(Outcome::Reussie);
            close(ix, &text("op").unwrap_or_default(), outcome, text("note").as_deref()).await
        }
        "annuler" => close(ix, &text("op").unwrap_or_default(), Outcome::Annulee, None).await,
        "liste" => list(ix).await,
        "absence" => {
            add_absence(ix, &text("du").unwrap_or_default(), text("au").as_deref(), text("motif").as_deref()).await
        }
        "absences" => show_absences(ix).await,
        _ => Ok(()),
    }
}

/// Ops ouvertes (`clore`, `annuler`) ou serveurs de jeu en cours (`creer`).
pub async fn autocomplete(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.autocomplete(Vec::new()).await;
    };
    if !permissions::can(ix, Perm::OpRepondre).await? {
        return ix.autocomplete(Vec::new()).await;
    }
    let guild = guild_id.to_string();
    let typed = options.focused.as_ref().map(|(_, value)| value.to_lowercase()).unwrap_or_default();
    let labelled: Vec<(String, String)> = match options.focused.as_ref().map(|(name, _)| name.as_str()) {
        Some("serveur") => cycles::active(&ix.ctx.db, &guild)
            .await?
            .into_iter()
            .map(|c| (server_label(&c.server_id, c.server_name.as_deref()), c.id))
            .collect(),
        _ => service::open(&ix.ctx.db, &guild).await?.iter().map(|op| (op_label(op), op.id.clone())).collect(),
    };
    let choices = labelled
        .into_iter()
        .filter(|(label, _)| label.to_lowercase().contains(&typed))
        .take(25)
        .map(|(label, id)| choice(&truncate(&label, 100), id))
        .collect();
    ix.autocomplete(choices).await
}

/// Libellé d'une op hors Markdown (autocomplétion, menus) : titre et date.
pub fn op_label(op: &Op) -> String {
    format!("{} — {}", views::op_title(op), format_date_label(op.starts_at))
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

/// Droit de répondre et appartenance au clan : rien au nom de quelqu'un d'extérieur.
async fn may_answer(ix: &Ix) -> Result<bool> {
    Ok(permissions::require(ix, Perm::OpRepondre).await?
        && permissions::require_member(ix, ix.user_id(), &ix.username()).await?)
}

/// Crée une op depuis la commande ou le formulaire du panneau.
pub async fn create(ix: &Ix, form: &OpForm) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::OpCreer).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    let created = match actions::create(&ix.ctx, &guild, form, &ix.user_id().to_string()).await? {
        Ok(created) => created,
        Err(message) => return say(ix, message).await,
    };
    let op = &created.op;
    let at = op.starts_at.unix();
    audit::record(ix, Entry::new(Action::OpCreate, None, views::journal_created(op))).await;
    let mut message = format!("📅 Op créée : **{}**, <t:{at}:F> (<t:{at}:R>).", views::op_title(op));
    let link = publish::link(&ix.ctx, op).await?;
    message.push_str(&views::publication_note(created.published, link.as_deref()));
    say(ix, message).await
}

/// Enregistre la réponse de la personne à une op.
pub async fn respond(ix: &Ix, op_id: &str, status: Status) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_answer(ix).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    match actions::respond(&ix.ctx, &guild, op_id, &ix.user_id().to_string(), status).await? {
        Ok(op) => {
            let mut text = format!("{} **{}** noté pour {}.", status.emoji(), status.label(), views::op_title(&op));
            if status.coming() {
                text.push_str(" Rappel en message privé 1 h puis 15 min avant.");
            }
            say(ix, text).await
        }
        Err(message) => say(ix, message).await,
    }
}

/// Clôt ou annule une op.
pub async fn close(ix: &Ix, op_id: &str, outcome: Outcome, note: Option<&str>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::OpCreer).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    let op = match actions::close(&ix.ctx, &guild, op_id.trim(), outcome, note, &ix.user_id().to_string()).await? {
        Ok(op) => op,
        Err(message) => return say(ix, message).await,
    };
    let (action, done) = match outcome {
        Outcome::Annulee => (Action::OpCancel, "annulée"),
        _ => (Action::OpClose, "close"),
    };
    audit::record(ix, Entry::new(action, None, views::journal_closed(&op, outcome))).await;
    say(ix, format!("{} Op {done} : **{}**.", outcome.emoji(), views::op_title(&op))).await
}

/// Ops ouvertes, avec la réponse de la personne.
pub async fn list(ix: &Ix) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::OpRepondre).await? {
        return Ok(());
    }
    let ops = service::open(&ix.ctx.db, &guild).await?;
    if ops.is_empty() {
        return say(ix, "📅 Aucune op prévue.").await;
    }
    let me = ix.user_id().to_string();
    let mut lines = vec!["📅 **Ops prévues**".to_owned()];
    for op in &ops {
        let mine = service::responses(&ix.ctx.db, &guild, &op.id)
            .await?
            .into_iter()
            .find(|r| r.user_id == me)
            .map_or_else(|| "pas encore répondu".to_owned(), |r| format!("{} {}", r.status.emoji(), r.status.label()));
        let at = op.starts_at.unix();
        let title = match publish::link(&ix.ctx, op).await? {
            Some(link) => format!("[{}]({link})", views::op_title(op)),
            None => views::op_title(op),
        };
        lines.push(format!("• {title} — <t:{at}:f> (<t:{at}:R>) · toi : {mine}"));
    }
    say(ix, lines.join("\n")).await
}

/// Déclare une absence de la personne.
pub async fn add_absence(ix: &Ix, from: &str, until: Option<&str>, reason: Option<&str>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_answer(ix).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    let (absence, applied) =
        match actions::add_absence(&ix.ctx, &guild, &ix.user_id().to_string(), from, until, reason).await? {
            Ok(added) => added,
            Err(message) => return say(ix, message).await,
        };
    let day = |d: jiff::civil::Date| d.strftime("%d/%m/%Y").to_string();
    let period = if absence.starts_on == absence.ends_on {
        format!("le {}", day(absence.starts_on))
    } else {
        format!("du {} au {}", day(absence.starts_on), day(absence.ends_on))
    };
    let mut text = format!("🗓️ Absence notée {period}.");
    if applied > 0 {
        text.push_str(&format!(" {applied} op(s) déjà prévue(s) te comptent absent."));
    }
    text.push_str(" Tu peux toujours répondre autrement sur une op.");
    say(ix, text).await
}

/// Absences de la personne, avec de quoi en retirer une.
pub async fn show_absences(ix: &Ix) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::OpRepondre).await? {
        return Ok(());
    }
    let list =
        service::absences(&ix.ctx.db, &guild, &ix.user_id().to_string(), service::paris_day(DbTime::now())).await?;
    let (text, rows) = views::absences(&list);
    ix.reply(Reply::ephemeral(text).with_components(rows)).await
}

/// Retire une absence de la personne.
pub async fn remove_absence(ix: &Ix, id: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::OpRepondre).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    if actions::remove_absence(&ix.ctx, &guild, &ix.user_id().to_string(), id).await? {
        say(ix, "🗓️ Absence retirée : les ops de la période attendent à nouveau ta réponse.").await
    } else {
        say(ix, "Cette absence n'existe plus.").await
    }
}

const VOICE_BOTH: &str =
    "Choisis : `categorie_vocaux:` pour régler la catégorie, ou `sans_vocaux:true` pour la retirer, pas les deux.";

/// `/config ops`.
pub fn config_subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new(
        "ops",
        "Ops : salon du panneau et des ops, catégorie des vocaux d'op (sans option : affiche)",
    )
    .option(
        ChannelBuilder::new("salon", "Salon du panneau, où chaque op est publiée avec son fil")
            .channel_types([ChannelType::GuildText]),
    )
    .option(
        ChannelBuilder::new("categorie_vocaux", "Catégorie des vocaux d'op (ouverts 30 min avant)")
            .channel_types([ChannelType::GuildCategory]),
    )
    .option(BooleanBuilder::new("sans_vocaux", "Oui : retire la catégorie, plus de vocal d'op"))
}

pub async fn config(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    let changes = config::Changes {
        channel_id: options.channel("salon").map(|id| id.to_string()),
        voice_category_id: options.channel("categorie_vocaux").map(|id| id.to_string()),
        clear_voice: options.boolean("sans_vocaux").unwrap_or(false),
    };
    if changes.clear_voice && changes.voice_category_id.is_some() {
        return ix.reply(Reply::ephemeral(VOICE_BOTH)).await;
    }
    let settings = if changes.is_empty() {
        config::get(&ix.ctx.db, &guild).await?
    } else {
        if !ix.has_permission(Permissions::MANAGE_GUILD) {
            return ix.reply(Reply::ephemeral(MANAGE_GUILD_ONLY)).await;
        }
        let settings = config::update(&ix.ctx.db, &guild, &changes, DbTime::now()).await?;
        if changes.channel_id.is_some() {
            publish::refresh_panel(&ix.ctx, &guild).await;
        }
        settings
    };
    let lines = [
        format!(
            "Salon des ops : {}",
            settings
                .channel_id
                .as_deref()
                .map_or("aucun (`/config ops salon:#…`)".to_owned(), |id| format!("<#{id}>"))
        ),
        format!(
            "Vocaux d'op : {}",
            settings
                .voice_category_id
                .as_deref()
                .map_or("pas de vocal (`/config ops categorie_vocaux:…`)".to_owned(), |id| format!("<#{id}>"))
        ),
    ];
    ix.reply(Reply::ephemeral(lines.join("\n"))).await
}
