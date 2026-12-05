//! Bouton « J'accepte » sous le règlement et formulaire de modification d'un
//! panneau.
//!
//! « J'accepte » est ouvert à toute personne présente sur le serveur, membre du
//! clan ou non : le règlement concerne tout le monde. C'est la seule écriture
//! faite au nom de quelqu'un hors du clan (sa date d'acceptation, effacée à son
//! départ du serveur).

use super::{
    Draft, Kind, commands,
    service::{self, Accepted},
    views::{self, RoleOutcome},
};
use crate::{
    discord::{
        commands::{modal_select, modal_text},
        interaction::{GUILD_ONLY, Ix, Reply},
    },
    util::{ids::CustomId, time::DbTime},
};
use anyhow::Result;
use twilight_http::request::AuditLogReason as _;
use twilight_model::{
    application::interaction::modal::ModalInteractionData,
    id::{Id, marker::RoleMarker},
};

pub async fn component(ix: &Ix, custom_id: &CustomId<'_>) -> Result<()> {
    match custom_id.action {
        "accept" => accept(ix).await,
        _ => Ok(()),
    }
}

/// « J'accepte » : pose le rôle d'acceptation s'il est réglé, note la date.
async fn accept(ix: &Ix) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    ix.defer(true).await?;
    let guild = guild_id.to_string();
    let user_id = ix.user_id();
    let role = service::accept_role(&ix.ctx.db, &guild).await?;
    let role_id = role.as_deref().and_then(|id| id.parse::<Id<RoleMarker>>().ok());
    let outcome = match (&role, role_id) {
        (Some(role), Some(role_id)) => {
            let added = ix.ctx.http.add_guild_member_role(guild_id, user_id, role_id).reason("Règlement accepté").await;
            match added {
                Ok(_) => RoleOutcome::Given(role),
                Err(error) => {
                    tracing::warn!(?error, %guild_id, %user_id, "règlement : rôle d'acceptation impossible à poser");
                    RoleOutcome::Refused(role)
                }
            }
        }
        _ => RoleOutcome::NotSet,
    };
    let accepted = service::accept(&ix.ctx.db, &guild, &user_id.to_string(), DbTime::now()).await?;
    if accepted == Accepted::New {
        ix.ctx.events.publish(&guild, crate::events::Topic::Infos);
    }
    ix.edit_text(views::accept_text(accepted, outcome)).await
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
