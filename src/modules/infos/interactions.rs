//! Bouton « J'accepte » sous le règlement et formulaire de modification d'un
//! panneau.
//!
//! « J'accepte » est cliquable par toute personne du serveur : le rôle
//! d'acceptation (s'il est réglé et sûr) est posé pour tout le monde, mais la
//! date n'est notée que pour un membre du clan. Rien n'est enregistré au nom de
//! quelqu'un d'extérieur ; devenu membre, il reclique pour que sa date soit notée.

use super::{
    AcceptRole, Draft, Kind, RoleStep, commands, config,
    service::{self, Accepted},
    views::{self, RoleOutcome},
};
use crate::{
    discord::{
        commands::{modal_select, modal_text},
        interaction::{GUILD_ONLY, Ix, Reply},
    },
    modules::permissions,
    util::{ids::CustomId, time::DbTime},
};
use anyhow::Result;
use twilight_http::request::AuditLogReason as _;
use twilight_model::{
    application::interaction::modal::ModalInteractionData,
    id::{
        Id,
        marker::{GuildMarker, RoleMarker, UserMarker},
    },
};

pub async fn component(ix: &Ix, custom_id: &CustomId<'_>) -> Result<()> {
    match (custom_id.action, custom_id.id) {
        ("accept", "reglement") => accept(ix).await,
        _ => Ok(()),
    }
}

/// « J'accepte » : pose le rôle d'acceptation s'il est réglé et sûr, note la
/// date si la personne est membre du clan.
async fn accept(ix: &Ix) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    ix.defer(true).await?;
    let guild = guild_id.to_string();
    let user_id = ix.user_id();
    let member = permissions::in_group(&ix.ctx, guild_id, user_id).await?;
    let role = service::accept_role(&ix.ctx.db, &guild).await?;
    let state = match role.as_deref() {
        None => AcceptRole::NotSet,
        Some(id) => match config::role_refusal(&ix.ctx, guild_id, id).await? {
            Some(refusal) => {
                tracing::warn!(%guild_id, role = id, %refusal, "règlement : rôle d'acceptation refusé au clic");
                AcceptRole::Unsafe
            }
            None => AcceptRole::Safe { id, held: holds(ix, guild_id, user_id, id) },
        },
    };
    let click = super::decide_click(member, state);
    let outcome = match click.role {
        RoleStep::None => RoleOutcome::NotSet,
        RoleStep::Unsafe => RoleOutcome::Unsafe,
        RoleStep::AlreadyHeld(id) => RoleOutcome::Given(id),
        RoleStep::Give(id) => give(ix, guild_id, user_id, id).await,
    };
    let accepted = if click.record {
        match service::note_acceptance(&ix.ctx.db, &guild, &user_id.to_string(), true, DbTime::now()).await {
            Ok(accepted) => accepted,
            // Le rôle est peut-être déjà posé : on répond quand même, sans prétendre avoir noté.
            Err(error) => {
                tracing::error!(?error, %guild_id, %user_id, "règlement : acceptation impossible à noter");
                None
            }
        }
    } else {
        None
    };
    if accepted == Some(Accepted::New) {
        ix.ctx.events.publish(&guild, crate::events::Topic::Infos);
    }
    ix.edit_text(views::accept_text(accepted, outcome)).await
}

/// La personne a déjà le rôle d'après le cache (évite un appel REST inutile).
fn holds(ix: &Ix, guild_id: Id<GuildMarker>, user_id: Id<UserMarker>, role: &str) -> bool {
    let Ok(role_id) = role.parse::<Id<RoleMarker>>() else { return false };
    ix.ctx.cache.member(guild_id, user_id).is_some_and(|m| m.roles().contains(&role_id))
}

async fn give<'a>(ix: &Ix, guild_id: Id<GuildMarker>, user_id: Id<UserMarker>, role: &'a str) -> RoleOutcome<'a> {
    let Ok(role_id) = role.parse::<Id<RoleMarker>>() else { return RoleOutcome::Refused(role) };
    match ix.ctx.http.add_guild_member_role(guild_id, user_id, role_id).reason("Règlement accepté").await {
        Ok(_) => RoleOutcome::Given(role),
        Err(error) => {
            tracing::warn!(?error, %guild_id, %user_id, "règlement : rôle d'acceptation impossible à poser");
            RoleOutcome::Refused(role)
        }
    }
}

pub async fn modal(ix: &Ix, custom_id: &CustomId<'_>, data: &ModalInteractionData) -> Result<()> {
    let Some(kind) = Kind::from_code(custom_id.id) else { return Ok(()) };
    if custom_id.action != "edit" {
        return Ok(());
    }
    let current = match ix.guild_id() {
        Some(guild_id) => service::get(&ix.ctx.db, &guild_id.to_string(), kind).await?.open,
        None => true,
    };
    let open = match modal_select(data, "etat").first().map(String::as_str) {
        Some("ouvert") => true,
        Some("ferme") => false,
        _ => current,
    };
    let draft = Draft {
        title: modal_text(data, "titre"),
        body: modal_text(data, "texte"),
        image_url: modal_text(data, "image"),
        footer: modal_text(data, "pied"),
        open,
    };
    match draft.check() {
        Ok(texts) => commands::save(ix, kind, texts).await,
        Err(message) => ix.reply(Reply::ephemeral(message)).await,
    }
}
