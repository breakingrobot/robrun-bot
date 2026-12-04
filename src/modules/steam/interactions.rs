//! Boutons Steam : panneaux (lier, profil, visibilité, abonnement) et
//! « Revérifier » du message privé « profil privé ».

use super::{State, api, commands, decide, service, store};
use crate::{
    discord::interaction::{GUILD_ONLY, Ix, Reply},
    discord::messages::parse_id,
    modules::permissions::{self, Perm},
    util::{ids::CustomId, time::DbTime},
};
use anyhow::Result;
use twilight_model::id::{Id, marker::GuildMarker};

/// Espace des `custom_id` du module.
pub const NAMESPACE: &str = "steam";

pub async fn button(ix: &Ix, custom_id: &CustomId<'_>) -> Result<()> {
    if custom_id.action == "recheck" {
        // Message privé : le serveur voyage dans l'identifiant du bouton.
        return match parse_id::<GuildMarker>(custom_id.id) {
            Some(guild_id) => recheck(ix, guild_id).await,
            None => Ok(()),
        };
    }
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    let guild = guild_id.to_string();
    let user = ix.user_id().to_string();
    match custom_id.action {
        "link" => commands::reply_link(ix, guild_id).await,
        "profile" => {
            if !permissions::require(ix, Perm::SteamVoir).await? {
                return Ok(());
            }
            commands::show_profile(ix, guild_id, ix.user_id(), &ix.username()).await
        }
        "visibility" => {
            let Some(link) = service::link_of(&ix.ctx.db, &guild, &user).await? else {
                return commands::reply_link(ix, guild_id).await;
            };
            commands::set_visible(ix, guild_id, link.hidden).await
        }
        "watch" => {
            let on = !store::watching(&ix.ctx.db, &guild, &user).await?;
            commands::set_alert(ix, guild_id, on).await
        }
        _ => Ok(()),
    }
}

/// Revérifie tout de suite un profil signalé privé.
async fn recheck(ix: &Ix, guild_id: Id<GuildMarker>) -> Result<()> {
    let ctx = &ix.ctx;
    let guild = guild_id.to_string();
    let user = ix.user_id().to_string();
    let Some(link) = service::link_of(&ctx.db, &guild, &user).await? else {
        return ix.reply(Reply::ephemeral("Ton compte Steam n'est plus lié sur ce serveur.")).await;
    };
    let Some(key) = ctx.config.steam_api_key.as_deref() else {
        return ix.reply(Reply::ephemeral("La relève Steam est coupée sur ce bot : réessaie plus tard.")).await;
    };
    ix.defer(true).await?;
    let summaries = match api::summaries(key, std::slice::from_ref(&link.steam_id)).await {
        Ok(summaries) => summaries,
        Err(error) => {
            tracing::warn!(?error, "revérification Steam impossible");
            return ix.edit(Reply::ephemeral("Steam ne répond pas : réessaie dans quelques minutes.")).await;
        }
    };
    // Compte absent de la réponse (supprimé ?) : rien n'est enregistré, comme à la relève.
    let Some(state) = summaries.iter().find(|s| s.steam_id == link.steam_id).map(api::Summary::state) else {
        return ix
            .edit(Reply::ephemeral(
                "Steam ne connaît plus ce compte : délie-le avec `/steam delier` puis lie le bon compte.",
            ))
            .await;
    };
    let change = service::observe(&ctx.db, &guild, &user, &state, DbTime::now()).await?;
    if decide::private_notice(&state, true) == decide::PrivateNotice::Clear {
        store::set_private_notified(&ctx.db, &guild, &user, None).await?;
    }
    if change.state_changed {
        super::changed(ctx, &guild).await;
    }
    let message = if state == State::Private {
        "Ton profil est toujours privé pour Steam. Vérifie que **Mon profil** et **Détails du jeu** sont sur \
         **Public** ; Steam peut mettre quelques minutes à appliquer le changement."
    } else {
        "C'est bon : ton profil Steam est public, ton temps de jeu est de nouveau suivi."
    };
    ix.edit(Reply::ephemeral(message)).await
}
