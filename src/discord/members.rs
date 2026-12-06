//! Membres des guildes, lus dans le cache.
//!
//! Avec l'intent GUILD_MEMBERS, le cache est tenu à jour par les événements
//! GUILD_MEMBER_ADD/UPDATE/REMOVE : une seule demande de membres (opcode 8,
//! fortement limité) à l'arrivée de chaque guilde suffit.

use crate::context::Ctx;
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};
use twilight_model::{
    gateway::payload::outgoing::RequestGuildMembers,
    guild::Permissions,
    id::{
        Id,
        marker::{GuildMarker, RoleMarker, UserMarker},
    },
};

/// Durée pendant laquelle « pas membre de ce serveur » n'est pas redemandé à Discord.
const ABSENT_FOR: Duration = Duration::from_secs(60);
/// Taille au-delà de laquelle la mémoire des absents est vidée.
const ABSENT_MAX: usize = 10_000;

/// Personnes que Discord a dites absentes d'un serveur, et quand.
static ABSENT: LazyLock<Mutex<Absent>> = LazyLock::new(Mutex::default);
type Absent = HashMap<(Id<GuildMarker>, Id<UserMarker>), Instant>;

fn absent() -> std::sync::MutexGuard<'static, Absent> {
    ABSENT.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Discord a-t-il dit récemment que cette personne n'est pas sur ce serveur ?
fn known_absent(guild_id: Id<GuildMarker>, user_id: Id<UserMarker>, now: Instant) -> bool {
    absent().get(&(guild_id, user_id)).is_some_and(|seen| now.duration_since(*seen) < ABSENT_FOR)
}

fn remember_absent(guild_id: Id<GuildMarker>, user_id: Id<UserMarker>, now: Instant) {
    let mut absent = absent();
    if absent.len() >= ABSENT_MAX {
        absent.retain(|_, seen| now.duration_since(*seen) < ABSENT_FOR);
        if absent.len() >= ABSENT_MAX {
            absent.clear();
        }
    }
    absent.insert((guild_id, user_id), now);
}

/// Rôles d'un membre : cache, sinon Discord. `None` si la personne n'est pas sur
/// le serveur (ou si Discord ne répond pas). Le cache connaît tous les membres
/// (intent GUILD_MEMBERS) : l'appel à Discord ne sert qu'au démarrage. Une
/// absence est retenue une minute, sinon n'importe qui, connecté au site sans
/// être du serveur, déclencherait un appel à Discord par requête.
pub async fn roles_of(ctx: &Ctx, guild_id: Id<GuildMarker>, user_id: Id<UserMarker>) -> Option<Vec<Id<RoleMarker>>> {
    if let Some(member) = ctx.cache.member(guild_id, user_id) {
        return Some(member.roles().to_vec());
    }
    let now = Instant::now();
    if known_absent(guild_id, user_id, now) {
        return None;
    }
    let found = match ctx.http.guild_member(guild_id, user_id).await {
        Ok(response) => response.model().await.ok().map(|member| member.roles),
        Err(_) => None,
    };
    if found.is_none() {
        remember_absent(guild_id, user_id, now);
    }
    found
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_absence_is_remembered_for_a_minute() {
        let (guild, user, other) = (Id::new(990_001), Id::new(990_002), Id::new(990_003));
        let seen = Instant::now();
        assert!(!known_absent(guild, user, seen));
        remember_absent(guild, user, seen);
        assert!(known_absent(guild, user, seen + Duration::from_secs(59)));
        assert!(!known_absent(guild, other, seen), "une autre personne");
        assert!(!known_absent(Id::new(990_004), user, seen), "un autre serveur");
        assert!(!known_absent(guild, user, seen + ABSENT_FOR), "redemandé à Discord passé une minute");
    }
}
