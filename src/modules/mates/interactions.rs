//! Boutons, menus et formulaires de la recherche de mates : « Chercher des
//! mates » et « Mes abonnements » depuis le panneau, « Rejoindre », « Quitter »
//! et « Clore » sur chaque recherche.

use super::{commands, service, views};
use crate::{
    discord::{
        commands::{modal_select, modal_text},
        interaction::{Ix, Reply},
    },
    util::ids::CustomId,
};
use anyhow::Result;
use twilight_model::application::interaction::{
    message_component::MessageComponentInteractionData, modal::ModalInteractionData,
};

pub async fn component(ix: &Ix, custom_id: &CustomId<'_>, data: &MessageComponentInteractionData) -> Result<()> {
    match custom_id.action {
        "new" => launch_modal(ix).await,
        "subs" => subscriptions_menu(ix).await,
        "subs-set" => match commands::set_subscriptions(ix, &data.values).await? {
            Some(text) => ix.update(Reply::text(text)).await,
            None => Ok(()),
        },
        "join" => commands::join(ix, custom_id.id).await,
        "leave" => commands::leave(ix, Some(custom_id.id)).await,
        "close" => commands::close(ix, custom_id.id).await,
        _ => Ok(()),
    }
}

/// Formulaire « Chercher des mates », ouvert seulement à qui peut chercher.
async fn launch_modal(ix: &Ix) -> Result<()> {
    if commands::guild_of(ix).await?.is_none() || !commands::may_act(ix).await? {
        return Ok(());
    }
    ix.modal(views::cid("new-modal", "panel"), "Chercher des mates".to_owned(), views::launch_fields()).await
}

/// Menu des abonnements, pré-coché.
async fn subscriptions_menu(ix: &Ix) -> Result<()> {
    let Some(guild) = commands::guild_of(ix).await? else { return Ok(()) };
    if !commands::may_act(ix).await? {
        return Ok(());
    }
    let current = service::subscriptions(&ix.ctx.db, &guild, &ix.user_id().to_string()).await?;
    let text = format!(
        "{}\nCoche les activités pour lesquelles être appelé à chaque nouvelle recherche.",
        commands::subscriptions_text(&current)
    );
    ix.reply(Reply::ephemeral(text).with_components(views::subscriptions_menu(&current))).await
}

pub async fn modal(ix: &Ix, custom_id: &CustomId<'_>, data: &ModalInteractionData) -> Result<()> {
    match custom_id.action {
        "new-modal" => {
            let activity = modal_select(data, "activite").into_iter().next().unwrap_or_default();
            let size = modal_select(data, "taille").first().and_then(|n| n.parse::<i64>().ok());
            let note = modal_text(data, "note");
            commands::launch(ix, &activity, size, Some(&note)).await
        }
        _ => Ok(()),
    }
}
