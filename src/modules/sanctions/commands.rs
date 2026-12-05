//! `/sanction` : avertir un membre, noter un fait, lever une sanction, voir
//! l'historique d'un membre. `/config sanctions` règle le rôle Modo.

use super::{
    Kind, LIFT_REASON_MAX, REASON_MAX, actions, history_text, journal_created, journal_lifted, modo_role_refusal,
    service::{self, Person},
};
use crate::{
    discord::{
        interaction::{GUILD_ONLY, Ix, MANAGE_GUILD_ONLY, Reply, choice},
        members::display_name,
        options::Options,
        site,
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
    guild::Permissions,
    id::{
        Id,
        marker::{RoleMarker, UserMarker},
    },
};
use twilight_util::builder::command::{
    BooleanBuilder, CommandBuilder, RoleBuilder, StringBuilder, SubCommandBuilder, UserBuilder,
};

/// Sanctions montrées par `/sanction historique` (le site montre tout).
const HISTORY_SHOWN: i64 = 25;

pub fn definition() -> Command {
    CommandBuilder::new("sanction", "Sanctions du staff : avertir, noter, lever, historique", CommandType::ChatInput)
        .contexts([InteractionContextType::Guild])
        .option(
            SubCommandBuilder::new("avertir", "Avertit un membre (il est prévenu en message privé)")
                .option(UserBuilder::new("membre", "Membre averti").required(true))
                .option(
                    StringBuilder::new("motif", "Motif, lu par le membre").required(true).max_length(REASON_MAX as u16),
                )
                .option(BooleanBuilder::new("prevenir", "Non : pas de message privé au membre (défaut : oui)")),
        )
        .option(
            SubCommandBuilder::new("noter", "Note un fait sur un membre (jamais montrée au membre)")
                .option(UserBuilder::new("membre", "Membre concerné").required(true))
                .option(
                    StringBuilder::new("texte", "Ce qu'il faut retenir").required(true).max_length(REASON_MAX as u16),
                ),
        )
        .option(
            SubCommandBuilder::new("lever", "Lève un avertissement ou une note (l'historique la garde)")
                .option(StringBuilder::new("sanction", "Sanction à lever").required(true).autocomplete(true))
                .option(StringBuilder::new("motif", "Pourquoi (facultatif)").max_length(LIFT_REASON_MAX as u16)),
        )
        .option(
            SubCommandBuilder::new("historique", "Historique des sanctions d'un membre")
                .option(UserBuilder::new("membre", "Membre").required(true)),
        )
        .build()
}

pub async fn handle(ix: &Ix, options: &Options) -> Result<()> {
    let text = |name: &str| options.string(name);
    let member = options.user("membre");
    match (options.sub(), member) {
        ("avertir", Some(user)) => {
            let notify = options.boolean("prevenir").unwrap_or(true);
            create(ix, (user, options.user_name(user)), Kind::Warning, &text("motif").unwrap_or_default(), notify).await
        }
        ("noter", Some(user)) => {
            create(ix, (user, options.user_name(user)), Kind::Note, &text("texte").unwrap_or_default(), false).await
        }
        ("lever", _) => lift(ix, &text("sanction").unwrap_or_default(), text("motif").as_deref()).await,
        ("historique", Some(user)) => history(ix, user, &options.user_name(user)).await,
        _ => Ok(()),
    }
}

/// Sanctions actives à lever : membre, nature, date.
pub async fn autocomplete(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.autocomplete(Vec::new()).await;
    };
    // Les motifs s'y lisent : il faut aussi voir l'historique.
    if !permissions::can(ix, Perm::SanctionGerer).await? || !permissions::can(ix, Perm::SanctionVoir).await? {
        return ix.autocomplete(Vec::new()).await;
    }
    let me = ix.user_id().to_string();
    let typed = options.focused.as_ref().map(|(_, value)| value.to_lowercase()).unwrap_or_default();
    let choices = service::active(&ix.ctx.db, &guild_id.to_string(), 100)
        .await?
        .into_iter()
        // Pas les sanctions qui visent la personne : elle ne peut pas les lever.
        .filter(|s| s.user_id != me)
        .map(|s| {
            let label = format!("{} — {} du {}", s.user_name, s.kind().label(), format_date_label(s.created_at));
            (format!("{label} : {}", s.reason.replace('\n', " ")), s.id)
        })
        .filter(|(label, _)| label.to_lowercase().contains(&typed))
        .take(25)
        .map(|(label, id)| choice(&truncate(&label, 100), id))
        .collect();
    ix.autocomplete(choices).await
}

/// Nom affiché de l'auteur de l'interaction (pseudo du serveur, sinon nom Discord).
fn my_name(ix: &Ix) -> String {
    ix.guild_id().and_then(|guild_id| display_name(&ix.ctx, guild_id, ix.user_id())).unwrap_or_else(|| ix.username())
}

/// Réponse éphémère, en tenant compte d'une réponse différée.
async fn say(ix: &Ix, text: impl Into<String>) -> Result<()> {
    let text = truncate(&text.into(), MESSAGE_LIMIT);
    if ix.answered() { ix.edit(Reply::text(text)).await } else { ix.reply(Reply::ephemeral(text)).await }
}

/// Avertit (`notify` : message privé) ou note. L'auteur et le membre visé font partie du clan.
async fn create(ix: &Ix, target: (Id<UserMarker>, String), kind: Kind, reason: &str, notify: bool) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else { return ix.reply(Reply::ephemeral(GUILD_ONLY)).await };
    let (target_id, target_name) = target;
    if !permissions::require(ix, Perm::SanctionGerer).await?
        || !permissions::require_member(ix, ix.user_id(), &ix.username()).await?
        || !permissions::require_member(ix, target_id, &target_name).await?
    {
        return Ok(());
    }
    ix.defer(true).await?;
    let (me, my_name) = (ix.user_id().to_string(), my_name(ix));
    let target_key = target_id.to_string();
    let target_name = display_name(&ix.ctx, guild_id, target_id).unwrap_or(target_name);
    let target = Person { id: &target_key, name: &target_name };
    let author = Person { id: &me, name: &my_name };
    let sanction = match actions::sanction(&ix.ctx, guild_id, target, kind, reason, author, notify).await? {
        Ok(sanction) => sanction,
        Err(message) => return say(ix, message).await,
    };
    let action = if kind == Kind::Warning { Action::SanctionWarn } else { Action::SanctionNote };
    audit::record(ix, Entry::new(action, Some(target_key.clone()), journal_created(&sanction))).await;
    let delivery = match sanction.notified {
        Some(true) => " Le membre est prévenu en message privé.",
        Some(false) => " Message privé refusé par Discord : préviens le membre autrement.",
        None if kind == Kind::Warning => " Le membre n'est pas prévenu.",
        None => "",
    };
    let done = if kind == Kind::Warning { "Avertissement enregistré" } else { "Note enregistrée" };
    let text = format!("{} {done} pour **{target_name}**.{delivery}", kind.emoji());
    let page = site::Page::Sanctions { membre: Some(target_id) };
    ix.edit(Reply::text(text).with_components(site::row_for(&ix.ctx, guild_id, page))).await
}

async fn lift(ix: &Ix, id: &str, reason: Option<&str>) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else { return ix.reply(Reply::ephemeral(GUILD_ONLY)).await };
    if !permissions::require(ix, Perm::SanctionGerer).await?
        || !permissions::require_member(ix, ix.user_id(), &ix.username()).await?
    {
        return Ok(());
    }
    let (me, my_name) = (ix.user_id().to_string(), my_name(ix));
    let by = Person { id: &me, name: &my_name };
    let sanction = match actions::lift(&ix.ctx, guild_id, id, by, reason).await? {
        Ok(sanction) => sanction,
        Err(message) => return say(ix, message).await,
    };
    audit::record(ix, Entry::new(Action::SanctionLift, Some(sanction.user_id.clone()), journal_lifted(&sanction)))
        .await;
    say(ix, format!("↩️ {} levée pour **{}**.", sanction.kind().label(), sanction.user_name)).await
}

async fn history(ix: &Ix, user: Id<UserMarker>, name: &str) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else { return ix.reply(Reply::ephemeral(GUILD_ONLY)).await };
    if !permissions::require(ix, Perm::SanctionVoir).await? {
        return Ok(());
    }
    let sanctions = service::list(&ix.ctx.db, &guild_id.to_string(), Some(&user.to_string()), HISTORY_SHOWN).await?;
    let name = display_name(&ix.ctx, guild_id, user).unwrap_or_else(|| name.to_owned());
    // Décompte en base : juste même au-delà des sanctions montrées, comme sur le site.
    let tally = service::tally_of(&ix.ctx.db, &guild_id.to_string(), &user.to_string()).await?;
    let reply = Reply::ephemeral(history_text(&name, tally, &sanctions)).with_components(site::row_for(
        &ix.ctx,
        guild_id,
        site::Page::Sanctions { membre: Some(user) },
    ));
    ix.reply(reply).await
}

/// `/config sanctions`.
pub fn config_subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new("sanctions", "Sanctions : rôle Modo (sans option : affiche)")
        .option(RoleBuilder::new("role_modo", "Rôle Modo : sanctions ouvertes à ses membres du clan"))
        .option(BooleanBuilder::new("sans_modo", "Oui : retire le rôle Modo, seuls les niveaux comptent"))
}

pub async fn config(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else { return ix.reply(Reply::ephemeral(GUILD_ONLY)).await };
    let guild = guild_id.to_string();
    let role = options.role("role_modo").map(|id| id.to_string());
    let clear = options.boolean("sans_modo").unwrap_or(false);
    if role.is_some() && clear {
        return ix.reply(Reply::ephemeral("Choisis : `role_modo` ou `sans_modo`, pas les deux.")).await;
    }
    if role.is_some() || clear {
        if !ix.has_permission(Permissions::MANAGE_GUILD) {
            return ix.reply(Reply::ephemeral(MANAGE_GUILD_ONLY)).await;
        }
        if let Some(role) = role.as_deref() {
            let ranks = permissions::service::roles(&ix.ctx.db, &guild).await?;
            let managed = role
                .parse::<u64>()
                .ok()
                .and_then(Id::<RoleMarker>::new_checked)
                .and_then(|id| ix.ctx.cache.role(id))
                .is_some_and(|r| r.resource().managed);
            if let Some(refusal) = modo_role_refusal(role, &guild, &ranks, managed) {
                return ix.reply(Reply::ephemeral(refusal)).await;
            }
        }
        service::set_modo_role(&ix.ctx.db, &guild, role.as_deref(), DbTime::now()).await?;
    }
    let modo = service::modo_role(&ix.ctx.db, &guild).await?;
    let line = match modo {
        Some(id) => {
            format!("Rôle Modo : <@&{id}> — ses membres du clan voient l'historique, avertissent, notent et lèvent.")
        }
        None => "Rôle Modo : aucun (`/config sanctions role_modo:@…`) — seuls les niveaux `sanction.voir` et \
                 `sanction.gerer` comptent."
            .to_owned(),
    };
    ix.reply(Reply::ephemeral(line)).await
}
