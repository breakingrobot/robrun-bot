//! Arrivées et départs du serveur : message de bienvenue et message de départ.
//!
//! Tout le monde est concerné, clan ou non : aucune garde membre, et rien n'est
//! enregistré au nom de la personne. Seule la mention de l'arrivant pingue ;
//! les erreurs Discord (salon supprimé, droits retirés) sont tracées.

use super::{Newcomer, Place, service};
use crate::{
    context::Ctx,
    discord::{
        members,
        messages::{self, Mentions, Outgoing, parse_id},
    },
    util::{format::mention, time::DbTime},
};
use twilight_model::{
    gateway::payload::incoming::MemberAdd,
    id::{Id, marker::GuildMarker},
    user::User,
};

/// Pseudo affiché d'un compte : nom global, sinon nom d'utilisateur.
fn shown_name(user: &User) -> String {
    user.global_name.clone().unwrap_or_else(|| user.name.clone())
}

/// Envoie un message dans un salon réglé, en traçant un refus de Discord.
async fn post(ctx: &Ctx, guild_id: Id<GuildMarker>, channel: &str, message: &Outgoing, what: &str) {
    let Some(channel_id) = parse_id(channel) else { return };
    if let Err(error) = messages::send(ctx, channel_id, message).await {
        tracing::warn!(%guild_id, %channel_id, ?error, "accueil : {what} impossible");
    }
}

/// Événement `MemberAdd` : message de bienvenue si le salon est réglé.
pub async fn on_member_add(ctx: &Ctx, added: &MemberAdd) {
    if added.user.bot {
        return;
    }
    let guild_id = added.guild_id;
    let settings = match service::get(&ctx.db, &guild_id.to_string()).await {
        Ok(settings) => settings,
        Err(error) => {
            tracing::error!(%guild_id, ?error, "accueil : réglages illisibles");
            return;
        }
    };
    let Some(channel) = settings.channel_id.as_deref() else { return };
    let guild = ctx.cache.guild(guild_id);
    let place = Place {
        guild_name: guild.as_ref().map(|g| g.name().to_owned()).unwrap_or_else(|| "le serveur".to_owned()),
        // Le cache compte l'arrivant : l'événement est appliqué avant d'arriver ici.
        member_count: guild.as_ref().and_then(|g| g.member_count()),
        now: DbTime::now(),
    };
    drop(guild);
    let newcomer = Newcomer {
        user_id: added.user.id.to_string(),
        name: added.nick.clone().unwrap_or_else(|| shown_name(&added.user)),
        avatar_url: members::avatar_url(&added.user),
    };
    let embed = super::welcome_embed(&settings, &newcomer, &place);
    // Seul l'arrivant est pingué ; le texte de l'embed ne pingue jamais.
    let message = Outgoing { content: Some(mention(added.user.id)), embeds: vec![embed], ..Outgoing::default() }
        .with_mentions(Mentions::Explicit { users: vec![added.user.id], roles: Vec::new(), everyone: false });
    post(ctx, guild_id, channel, &message, "message de bienvenue").await;
}

/// Événement `MemberRemove` : message de départ, sans mention, s'il est actif.
/// L'effacement des données du partant reste l'affaire de `depart`.
pub async fn on_member_remove(ctx: &Ctx, guild_id: Id<GuildMarker>, user: &User) {
    if user.bot || ctx.cache.current_user().is_some_and(|me| me.id == user.id) {
        return;
    }
    let settings = match service::get(&ctx.db, &guild_id.to_string()).await {
        Ok(settings) => settings,
        Err(error) => {
            tracing::error!(%guild_id, ?error, "accueil : réglages illisibles");
            return;
        }
    };
    let Some(channel) = super::goodbye_channel(&settings) else { return };
    let message = Outgoing::text(super::goodbye_text(&shown_name(user)));
    post(ctx, guild_id, channel, &message, "message de départ").await;
}
