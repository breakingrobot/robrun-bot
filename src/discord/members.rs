//! Membres des guildes, lus dans le cache.
//!
//! Avec l'intent GUILD_MEMBERS, le cache est tenu à jour par les événements
//! GUILD_MEMBER_ADD/UPDATE/REMOVE : une seule demande de membres (opcode 8,
//! fortement limité) à l'arrivée de chaque guilde suffit.

use crate::context::Ctx;
use twilight_model::{
    gateway::payload::outgoing::RequestGuildMembers,
    guild::Permissions,
    id::{
        Id,
        marker::{GuildMarker, RoleMarker, UserMarker},
    },
};

pub fn request_all_members(ctx: &Ctx, guild_id: Id<GuildMarker>) {
    let Some(sender) = ctx.sender_for(guild_id) else {
        return;
    };
    let request = RequestGuildMembers::builder(guild_id).query("", None);
    if let Err(error) = sender.command(&request) {
        tracing::warn!(%guild_id, %error, "demande des membres impossible");
    }
}

/// Pseudo affiché : surnom de serveur, sinon nom global, sinon nom d'utilisateur.
pub fn display_name(ctx: &Ctx, guild_id: Id<GuildMarker>, user_id: Id<UserMarker>) -> Option<String> {
    let nick = ctx.cache.member(guild_id, user_id).and_then(|m| m.nick().map(str::to_owned));
    nick.or_else(|| ctx.cache.user(user_id).map(|u| u.global_name.clone().unwrap_or_else(|| u.name.clone())))
}

pub fn guild_icon_url(ctx: &Ctx, guild_id: Id<GuildMarker>) -> Option<String> {
    let guild = ctx.cache.guild(guild_id)?;
    let icon = guild.icon()?;
    let ext = if icon.is_animated() { "gif" } else { "png" };
    Some(format!("https://cdn.discordapp.com/icons/{guild_id}/{icon}.{ext}"))
}

pub fn avatar_url(user: &twilight_model::user::User) -> String {
    match user.avatar {
        Some(hash) => {
            let ext = if hash.is_animated() { "gif" } else { "png" };
            format!("https://cdn.discordapp.com/avatars/{}/{hash}.{ext}", user.id)
        }
        None => format!("https://cdn.discordapp.com/embed/avatars/{}.png", (user.id.get() >> 22) % 6),
    }
}

/// Permissions du membre sur le serveur (rôles, propriétaire, administrateur),
/// sans les surcharges d'un salon : une permission accordée dans un seul salon
/// ne donne pas de droit ailleurs.
pub fn guild_permissions(
    ctx: &Ctx,
    guild_id: Id<GuildMarker>,
    user_id: Id<UserMarker>,
    roles: &[Id<RoleMarker>],
) -> Permissions {
    if ctx.cache.guild(guild_id).is_some_and(|g| g.owner_id() == user_id) {
        return Permissions::all();
    }
    let everyone = ctx.cache.role(guild_id.cast()).map(|r| r.resource().permissions).unwrap_or_else(Permissions::empty);
    let permissions =
        roles.iter().filter_map(|id| ctx.cache.role(*id)).fold(everyone, |acc, role| acc | role.resource().permissions);
    if permissions.contains(Permissions::ADMINISTRATOR) { Permissions::all() } else { permissions }
}
