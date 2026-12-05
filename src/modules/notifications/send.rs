//! Envoi d'une notification selon les réglages de chacun : messages privés
//! pour les uns, un message qui mentionne les autres dans le salon du module.
//! Les erreurs Discord (messages privés fermés, salon supprimé) sont tracées
//! sans faire échouer l'action qui a précédé.
//!
//! Brancher un module : construire un [`Notice`] puis
//! `notifications::send::deliver(ctx, guild, Kind::…, &users, &notice).await`.

use super::{Kind, Plan, plan, service};
use crate::{
    context::Ctx,
    discord::messages::{self, Mentions, Outgoing, is_forbidden, is_rejected, parse_id},
    modules::permissions,
    util::time::DbTime,
};
use anyhow::Result;
use twilight_model::id::{
    Id,
    marker::{ChannelMarker, GuildMarker, UserMarker},
};

/// Mentions par message dans un salon : au-delà, plusieurs messages.
const MENTIONS_PER_MESSAGE: usize = 40;

/// Ce qu'il faut envoyer.
pub struct Notice<'a> {
    /// Message privé.
    pub dm: Outgoing,
    /// Salon où mentionner ceux qui ont choisi la mention ; `None` : ils
    /// reçoivent le message privé.
    pub channel: Option<Id<ChannelMarker>>,
    /// Texte du message de mention, d'après les personnes mentionnées (qui
    /// doivent y figurer en `<@id>`).
    pub mention: &'a (dyn Fn(&[String]) -> String + Sync),
}

impl<'a> Notice<'a> {
    /// Notification sans salon : message privé pour qui veut être prévenu.
    pub fn dm_only(dm: Outgoing) -> Self {
        Self { dm, channel: None, mention: &|_| String::new() }
    }
}

/// « 🔔 <@a> <@b> » suivi du texte : la forme courante d'un message de mention.
pub fn mention_line(users: &[String], text: &str) -> String {
    let mentions: Vec<String> = users.iter().map(|user| format!("<@{user}>")).collect();
    format!("🔔 {} {text}", mentions.join(" "))
}

/// Prévient `users` d'une notification `kind` selon leurs réglages, et
/// renvoie qui a été prévenu et comment.
pub async fn deliver(ctx: &Ctx, guild: &str, kind: Kind, users: &[String], notice: &Notice<'_>) -> Result<Plan> {
    let rules = service::rules(&ctx.db, guild, kind).await?;
    let plan = plan(kind, users, &rules, DbTime::now(), notice.channel.is_some());
    for user in &plan.dm {
        let Some(user_id) = parse_id::<UserMarker>(user) else { continue };
        if let Err(error) = dm(ctx, user_id, &notice.dm).await {
            tracing::debug!(%guild, %user_id, kind = kind.code(), ?error, "notification en message privé impossible");
        }
    }
    if let Some(channel) = notice.channel {
        for chunk in plan.mention.chunks(MENTIONS_PER_MESSAGE) {
            let users: Vec<Id<UserMarker>> = chunk.iter().filter_map(|user| parse_id(user)).collect();
            let message = Outgoing::text((notice.mention)(chunk)).with_mentions(Mentions::Explicit {
                users,
                roles: Vec::new(),
                everyone: false,
            });
            if let Err(error) = messages::send(ctx, channel, &message).await {
                tracing::warn!(%guild, %channel, kind = kind.code(), ?error, "notification par mention impossible");
            }
        }
    }
    Ok(plan)
}

/// Envoie un message privé. `false` si la personne n'accepte pas les messages
/// privés du bot (cas normal, pas une erreur).
pub async fn dm(ctx: &Ctx, user_id: Id<UserMarker>, message: &Outgoing) -> Result<bool> {
    let channel = match ctx.http.create_private_channel(user_id).await {
        Ok(response) => response.model().await?,
        Err(error) if is_rejected(&error) => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    match messages::send(ctx, channel.id, message).await {
        Ok(_) => Ok(true),
        Err(error) => match error.downcast_ref::<twilight_http::Error>() {
            // 403 ou « Cannot send messages to this user » (50007) : messages privés fermés.
            Some(http) if is_forbidden(http) || is_rejected(http) => Ok(false),
            _ => Err(error),
        },
    }
}

/// Membres du clan présents dans le cache du serveur (rôle membre, lieutenant ou lead).
pub async fn clan_members(ctx: &Ctx, guild_id: Id<GuildMarker>) -> Result<Vec<String>> {
    let roles = permissions::service::roles(&ctx.db, &guild_id.to_string()).await?;
    let Some(ids) = ctx.cache.guild_members(guild_id) else { return Ok(Vec::new()) };
    let mut members: Vec<String> = ids
        .iter()
        .filter_map(|user| {
            let member = ctx.cache.member(guild_id, *user)?;
            let held: Vec<String> = member.roles().iter().map(ToString::to_string).collect();
            roles.in_group(&held).then(|| user.to_string())
        })
        .collect();
    members.sort();
    Ok(members)
}
