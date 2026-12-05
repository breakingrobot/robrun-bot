//! `/bonplan` : proposer, parcourir, voir, voter ; relire, valider, refuser,
//! retirer pour le staff. Les mêmes actions passent par le panneau et les
//! boutons de chaque fiche (`interactions.rs`).

use super::{
    BODY_MAX, Category, LINK_MAX, REASON_MAX, Status, TITLE_MAX, Withdrawal,
    actions::{self, Decision, Input},
    config, publish,
    service::{self, Filter, Plan},
    views::{self, Viewer},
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
use twilight_util::builder::command::{ChannelBuilder, CommandBuilder, StringBuilder, SubCommandBuilder};

fn categories() -> impl Iterator<Item = (String, String)> {
    Category::ALL.iter().map(|c| (format!("{} {}", c.emoji(), c.label()), c.code().to_owned()))
}

fn plan_option(description: &str) -> StringBuilder {
    StringBuilder::new("bonplan", description).required(true).autocomplete(true)
}

pub fn definition() -> Command {
    CommandBuilder::new("bonplan", "Bons plans du clan : proposer, parcourir, voter", CommandType::ChatInput)
        .contexts([InteractionContextType::Guild])
        .option(
            SubCommandBuilder::new("proposer", "Propose un bon plan : le staff le relit avant publication")
                .option(StringBuilder::new("titre", "Titre court").required(true).max_length(TITLE_MAX as u16))
                .option(StringBuilder::new("categorie", "Catégorie").required(true).choices(categories()))
                .option(StringBuilder::new("texte", "Le bon plan, expliqué").required(true).max_length(BODY_MAX as u16))
                .option(
                    StringBuilder::new("lien", "Lien https vers une capture ou une source (facultatif)")
                        .max_length(LINK_MAX as u16),
                ),
        )
        .option(
            SubCommandBuilder::new("liste", "Bons plans validés, les plus utiles d'abord")
                .option(StringBuilder::new("categorie", "Catégorie (défaut : toutes)").choices(categories())),
        )
        .option(SubCommandBuilder::new("voir", "Ouvre un bon plan").option(plan_option("Bon plan")))
        .option(
            SubCommandBuilder::new("voter", "Vote 👍 pour un bon plan, ou retire ton vote")
                .option(plan_option("Bon plan")),
        )
        .option(SubCommandBuilder::new("mes", "Tes propositions et où elles en sont"))
        .option(SubCommandBuilder::new("attente", "Staff : propositions à relire"))
        .option(SubCommandBuilder::new("valider", "Staff : valide une proposition").option(plan_option("Proposition")))
        .option(
            SubCommandBuilder::new("refuser", "Staff : refuse une proposition")
                .option(plan_option("Proposition"))
                .option(
                    StringBuilder::new("motif", "Motif, montré à l'auteur (facultatif)").max_length(REASON_MAX as u16),
                ),
        )
        .option(
            SubCommandBuilder::new("retirer", "Retire ta proposition en attente ; staff : retire un bon plan validé")
                .option(plan_option("Bon plan")),
        )
        .build()
}

pub async fn handle(ix: &Ix, options: &Options) -> Result<()> {
    let text = |name: &str| options.string(name);
    let plan = || text("bonplan").unwrap_or_default();
    match options.sub() {
        "proposer" => {
            let (title, category, body) = (
                text("titre").unwrap_or_default(),
                text("categorie").unwrap_or_default(),
                text("texte").unwrap_or_default(),
            );
            let link = text("lien");
            let input = Input { title: &title, body: &body, category: &category, link: link.as_deref() };
            propose(ix, input).await
        }
        "liste" => browse(ix, text("categorie").as_deref().and_then(Category::from_code), false).await,
        "voir" => show(ix, &plan(), false).await,
        "voter" => vote(ix, &plan(), false).await,
        "mes" => mine(ix).await,
        "attente" => waiting(ix, false).await,
        "valider" => review(ix, &plan(), Decision::Validate, false).await,
        "refuser" => {
            let reason = text("motif");
            review(ix, &plan(), Decision::Refuse(reason.as_deref()), false).await
        }
        "retirer" => withdraw(ix, &plan(), false).await,
        _ => Ok(()),
    }
}

/// Bons plans visibles de la personne ; `valider` et `refuser` : ceux en attente.
pub async fn autocomplete(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.autocomplete(Vec::new()).await;
    };
    if !permissions::can(ix, Perm::BonPlanProposer).await? {
        return ix.autocomplete(Vec::new()).await;
    }
    let guild = guild_id.to_string();
    let me = ix.user_id().to_string();
    let manager = permissions::can(ix, Perm::BonPlanValider).await?;
    let typed = options.focused.as_ref().map(|(_, value)| value.to_lowercase()).unwrap_or_default();
    let filter = match options.sub() {
        "valider" | "refuser" if manager => Filter { status: Some(Status::EnAttente), ..Filter::default() },
        "valider" | "refuser" => return ix.autocomplete(Vec::new()).await,
        "voter" => Filter { status: Some(Status::Valide), ..Filter::default() },
        _ => Filter::default(),
    };
    let choices = service::list(&ix.ctx.db, &guild, &filter)
        .await?
        .into_iter()
        .filter(|plan| super::may_see(&me, &plan.author, plan.status(), manager))
        .map(|plan| (views::plan_label(&plan), plan.id))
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

/// Réponse éphémère avec composants ; `update` : remplace le message du composant cliqué.
async fn show_reply(
    ix: &Ix,
    text: String,
    components: Vec<twilight_model::channel::message::Component>,
    update: bool,
) -> Result<()> {
    if ix.answered() {
        return ix.edit(Reply::text(text).with_components(components)).await;
    }
    let reply = Reply::ephemeral(text).with_components(components);
    if update { ix.update(reply).await } else { ix.reply(reply).await }
}

/// Accuse réception avant une écriture : le panneau se met à jour avant la réponse.
/// `update` : la fiche cliquée sera remplacée ; sinon, réponse éphémère.
async fn defer(ix: &Ix, update: bool) -> Result<()> {
    if update { ix.defer_update().await } else { ix.defer(true).await }
}

/// Serveur de l'interaction, ou réponse « en serveur uniquement ».
pub async fn guild_of(ix: &Ix) -> Result<Option<String>> {
    match ix.guild_id() {
        Some(guild_id) => Ok(Some(guild_id.to_string())),
        None => ix.reply(Reply::ephemeral(GUILD_ONLY)).await.map(|()| None),
    }
}

/// Droit `bonplan.proposer` et appartenance au clan : rien au nom de quelqu'un d'extérieur.
pub async fn may_act(ix: &Ix) -> Result<bool> {
    Ok(permissions::require(ix, Perm::BonPlanProposer).await?
        && permissions::require_member(ix, ix.user_id(), &ix.username()).await?)
}

/// Droit `bonplan.valider` et appartenance au clan.
async fn may_manage(ix: &Ix) -> Result<bool> {
    Ok(permissions::require(ix, Perm::BonPlanValider).await?
        && permissions::require_member(ix, ix.user_id(), &ix.username()).await?)
}

pub async fn propose(ix: &Ix, input: Input<'_>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_act(ix).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    match actions::propose(&ix.ctx, &guild, input, &ix.user_id().to_string()).await? {
        Ok(plan) => {
            say(ix, format!("📝 Merci ! **{}** attend la relecture du staff ; `/bonplan mes` pour suivre.", plan.title))
                .await
        }
        Err(refusal) => say(ix, refusal.message).await,
    }
}

/// Bons plans validés, d'une catégorie ou de toutes.
pub async fn browse(ix: &Ix, category: Option<Category>, update: bool) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::BonPlanProposer).await? {
        return Ok(());
    }
    let filter = Filter { status: Some(Status::Valide), category, limit: Some(views::LIST_LIMIT), ..Filter::default() };
    let plans = service::list(&ix.ctx.db, &guild, &filter).await?;
    let (text, components) = views::list("Bons plans", &plans, category, true);
    show_reply(ix, text, components, update).await
}

/// Propositions de la personne, tous statuts.
pub async fn mine(ix: &Ix) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::BonPlanProposer).await? {
        return Ok(());
    }
    let me = ix.user_id().to_string();
    let filter = Filter { author: Some(&me), limit: Some(views::LIST_LIMIT), ..Filter::default() };
    let plans = service::list(&ix.ctx.db, &guild, &filter).await?;
    let (text, components) = views::list("Tes propositions", &plans, None, false);
    show_reply(ix, text, components, false).await
}

/// Propositions en attente (staff).
pub async fn waiting(ix: &Ix, update: bool) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::BonPlanValider).await? {
        return Ok(());
    }
    let filter = Filter { status: Some(Status::EnAttente), limit: Some(views::LIST_LIMIT), ..Filter::default() };
    let plans = service::list(&ix.ctx.db, &guild, &filter).await?;
    let (text, components) = views::list("À relire", &plans, None, false);
    show_reply(ix, text, components, update).await
}

/// Fiche d'un bon plan avec ses boutons.
async fn card(ix: &Ix, guild: &str, plan: &Plan) -> Result<(String, Vec<twilight_model::channel::message::Component>)> {
    let me = ix.user_id().to_string();
    // Hors du clan, aucun geste : comme sur le site, la fiche se lit sans boutons.
    let member = match ix.guild_id() {
        Some(guild_id) => permissions::in_group(&ix.ctx, guild_id, ix.user_id()).await?,
        None => false,
    };
    if !member {
        return Ok((views::plan_text(plan), Vec::new()));
    }
    let manager = permissions::can(ix, Perm::BonPlanValider).await?;
    let voted = service::voted_by(&ix.ctx.db, guild, &me).await?.contains(&plan.id);
    Ok((views::plan_text(plan), views::plan_buttons(plan, Viewer { me: &me, manager, voted })))
}

/// Ouvre un bon plan (éphémère) ; `update` : à la place de la liste.
pub async fn show(ix: &Ix, id: &str, update: bool) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::BonPlanProposer).await? {
        return Ok(());
    }
    let manager = permissions::can(ix, Perm::BonPlanValider).await?;
    let plan = match actions::find(&ix.ctx.db, &guild, id, &ix.user_id().to_string(), manager).await? {
        Ok(plan) => plan,
        Err(refusal) => return say(ix, refusal.message).await,
    };
    let (text, components) = card(ix, &guild, &plan).await?;
    show_reply(ix, text, components, update).await
}

/// Vote 👍 ou retire son vote ; `update` : la fiche se met à jour sur place.
pub async fn vote(ix: &Ix, id: &str, update: bool) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_act(ix).await? {
        return Ok(());
    }
    defer(ix, update).await?;
    match actions::vote(&ix.ctx, &guild, id, &ix.user_id().to_string()).await? {
        Ok((plan, _)) if update => {
            let (text, components) = card(ix, &guild, &plan).await?;
            show_reply(ix, text, components, true).await
        }
        Ok((plan, true)) => say(ix, format!("👍 Vote compté pour **{}** ({} en tout).", plan.title, plan.votes)).await,
        Ok((plan, false)) => say(ix, format!("Vote retiré pour **{}** ({} en tout).", plan.title, plan.votes)).await,
        Err(refusal) => say(ix, refusal.message).await,
    }
}

/// Valide ou refuse une proposition (journalisé).
pub async fn review(ix: &Ix, id: &str, decision: Decision<'_>, update: bool) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_manage(ix).await? {
        return Ok(());
    }
    defer(ix, update).await?;
    let plan = match actions::review(&ix.ctx, &guild, id, decision, &ix.user_id().to_string()).await? {
        Ok(plan) => plan,
        Err(refusal) => return say(ix, refusal.message).await,
    };
    let (action, text) = match decision {
        Decision::Validate => (Action::BonPlanValide, format!("✅ **{}** est validé : il est en ligne.", plan.title)),
        Decision::Refuse(_) => (Action::BonPlanRefuse, format!("❌ **{}** est refusé.", plan.title)),
    };
    audit::record(ix, Entry::new(action, None, views::journal(&plan))).await;
    if update {
        let (card_text, components) = card(ix, &guild, &plan).await?;
        return show_reply(ix, format!("{text}\n\n{card_text}"), components, true).await;
    }
    say(ix, text).await
}

/// Retire un bon plan : sa proposition en attente, ou (staff) un bon plan validé, journalisé.
pub async fn withdraw(ix: &Ix, id: &str, update: bool) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_act(ix).await? {
        return Ok(());
    }
    let manager = permissions::can(ix, Perm::BonPlanValider).await?;
    defer(ix, update).await?;
    let (plan, withdrawal) = match actions::withdraw(&ix.ctx, &guild, id, &ix.user_id().to_string(), manager).await? {
        Ok(done) => done,
        Err(refusal) => return say(ix, refusal.message).await,
    };
    let text = match withdrawal {
        Withdrawal::Delete => format!("🗑️ Ta proposition **{}** est retirée.", plan.title),
        Withdrawal::Retire => {
            audit::record(ix, Entry::new(Action::BonPlanRetire, None, views::journal(&plan))).await;
            format!("🗑️ **{}** est retiré des bons plans.", plan.title)
        }
    };
    if update {
        return show_reply(ix, text, Vec::new(), true).await;
    }
    say(ix, text).await
}

/// `/config bonsplans`.
pub fn config_subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new("bonsplans", "Bons plans : salon du panneau (sans option : affiche)")
        .option(ChannelBuilder::new("salon", "Salon du panneau des bons plans").channel_types([ChannelType::GuildText]))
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
            publish::refresh(&ix.ctx, &guild).await;
            settings
        }
    };
    let channel =
        settings.channel_id.map_or("aucun (`/config bonsplans salon:#…`)".to_owned(), |id| format!("<#{id}>"));
    ix.reply(Reply::ephemeral(format!("Salon des bons plans : {channel}"))).await
}
