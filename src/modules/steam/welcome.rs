//! Accueil Steam : message privé à l'arrivée du rôle membre pour lier son
//! compte, relancé à J+1 et J+3 tant que le compte n'est pas lié.

use super::{decide, dm, service, store};
use crate::{
    context::Ctx,
    modules::permissions::{self, Roles},
    util::time::DbTime,
};
use anyhow::Result;
use twilight_model::{
    gateway::payload::incoming::MemberUpdate,
    id::{
        Id,
        marker::{GuildMarker, RoleMarker, UserMarker},
    },
};

/// Messages d'accueil au plus : le premier et deux relances.
pub const MAX_SENT: i64 = 3;

fn guild_name(ctx: &Ctx, guild_id: Id<GuildMarker>) -> String {
    ctx.cache.guild(guild_id).map(|g| g.name().to_owned()).unwrap_or_else(|| "ton clan".to_owned())
}

/// Lance l'accueil Steam d'un nouveau membre : premier message privé avec le
/// lien de liaison, relances ensuite. Sans effet si le membre est déjà lié,
/// déjà accueilli, ou si l'accueil est coupé sur le serveur. Appelé à l'arrivée
/// du rôle membre, et par l'acceptation d'une candidature. Rend `None` si rien
/// n'est parti, sinon si le message privé a été remis.
pub async fn start(ctx: &Ctx, guild_id: Id<GuildMarker>, user_id: Id<UserMarker>) -> Result<Option<bool>> {
    let guild = guild_id.to_string();
    let user = user_id.to_string();
    if !store::config(&ctx.db, &guild).await?.welcome
        || service::link_of(&ctx.db, &guild, &user).await?.is_some()
        || store::welcome_of(&ctx.db, &guild, &user).await?.is_some()
    {
        return Ok(None);
    }
    let message = dm::welcome(&guild_name(ctx, guild_id), super::link_url(ctx, guild_id), false);
    let delivered = dm::send(ctx, user_id, &message).await?;
    // Noté même sans livraison : des messages privés fermés le resteront aux relances.
    store::record_welcome(&ctx.db, &guild, &user, DbTime::now()).await?;
    tracing::info!(%guild_id, %user_id, delivered, "accueil Steam envoyé");
    Ok(Some(delivered))
}

fn in_group(roles: &Roles, ids: &[Id<RoleMarker>]) -> bool {
    roles.in_group(&ids.iter().map(ToString::to_string).collect::<Vec<_>>())
}

/// Rôles d'un membre mis à jour : il vient d'entrer dans le clan ? `previous` :
/// rôles d'avant (cache), `None` s'ils sont inconnus (rien n'est alors envoyé).
pub async fn on_member_update(ctx: &Ctx, update: &MemberUpdate, previous: Option<&[Id<RoleMarker>]>) {
    let Some(previous) = previous else { return };
    if update.user.bot {
        return;
    }
    let result = async {
        let roles = crate::modules::permissions::service::roles(&ctx.db, &update.guild_id.to_string()).await?;
        if !in_group(&roles, previous) && in_group(&roles, &update.roles) {
            start(ctx, update.guild_id, update.user.id).await?;
        }
        anyhow::Ok(())
    }
    .await;
    if let Err(error) = result {
        tracing::warn!(?error, guild_id = %update.guild_id, user_id = %update.user.id, "accueil Steam impossible");
    }
}

/// Envoie les relances dues, tous serveurs confondus.
pub async fn relaunch_due(ctx: &Ctx) -> Result<()> {
    let now = DbTime::now();
    for (guild, user, first_sent, sent) in store::pending_welcomes(&ctx.db, MAX_SENT).await? {
        if !decide::welcome_due(sent, first_sent, now) {
            continue;
        }
        let (Some(guild_id), Some(user_id)) =
            (guild.parse().ok().and_then(Id::new_checked), user.parse().ok().and_then(Id::new_checked))
        else {
            continue;
        };
        // Parti du clan entre-temps : plus de relance.
        if !permissions::in_group(ctx, guild_id, user_id).await? {
            store::record_welcome(&ctx.db, &guild, &user, now).await?;
            continue;
        }
        let message = dm::welcome(&guild_name(ctx, guild_id), super::link_url(ctx, guild_id), true);
        if let Err(error) = dm::send(ctx, user_id, &message).await {
            tracing::warn!(?error, %guild_id, %user_id, "relance d'accueil Steam impossible");
        }
        store::record_welcome(&ctx.db, &guild, &user, now).await?;
    }
    Ok(())
}
