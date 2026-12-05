//! Publication d'une annonce du staff, partagée par `/annonces publier` et le
//! site : salon vérifié dans le cache (le bot doit pouvoir y écrire), envoi,
//! historique, direct du site. Le journal reste à l'appelant (auteur Discord
//! ou site).

use super::{
    Draft, Mention, channel_problem,
    service::{self, Posted, StaffAnnonce},
};
use crate::{
    context::Ctx,
    discord::messages::{self, Outgoing, is_forbidden, is_not_found},
    events::Topic,
    util::time::DbTime,
};
use anyhow::Result;
use twilight_model::{
    channel::ChannelType,
    guild::Permissions,
    id::{
        Id,
        marker::{ChannelMarker, GuildMarker},
    },
};

pub const NO_CHANNEL: &str =
    "Salon introuvable sur ce serveur : choisis un salon textuel ou d'annonces que le bot voit.";
const REFUSED: &str = "Discord a refusé la publication : vérifie que le bot peut écrire et intégrer des liens dans \
                       ce salon, puis réessaie.";

/// Salon où publier : du serveur, textuel ou d'annonces, où le bot peut
/// écrire (et pinguer la mention choisie). Sinon, ce qui ne va pas.
pub fn check_channel(
    ctx: &Ctx,
    guild_id: Id<GuildMarker>,
    channel: &str,
    mention: &Mention,
) -> Result<Id<ChannelMarker>, String> {
    let channel_id = channel.trim().parse::<Id<ChannelMarker>>().map_err(|_| NO_CHANNEL.to_owned())?;
    let known = ctx.cache.channel(channel_id).is_some_and(|c| {
        c.guild_id == Some(guild_id) && matches!(c.kind, ChannelType::GuildText | ChannelType::GuildAnnouncement)
    });
    if !known {
        return Err(NO_CHANNEL.to_owned());
    }
    let perms = ctx.cache.permissions().in_channel(ctx.bot_user_id, channel_id).unwrap_or(Permissions::empty());
    let role_mentionable = match mention {
        Mention::Role(role_id) => match ctx.cache.role(*role_id) {
            Some(role) if role.guild_id() == guild_id => role.resource().mentionable,
            _ => return Err("Rôle introuvable sur ce serveur : choisis-le dans la liste.".to_owned()),
        },
        _ => false,
    };
    match channel_problem(perms, mention, role_mentionable) {
        Some(problem) => Err(problem.to_owned()),
        None => Ok(channel_id),
    }
}

/// Publie l'annonce au nom du bot et la garde dans l'historique. `Err(message)`
/// pour ce que l'auteur peut corriger (salon, droits du bot).
pub async fn publish(
    ctx: &Ctx,
    guild_id: Id<GuildMarker>,
    channel: &str,
    draft: &Draft,
    author: &str,
) -> Result<Result<StaffAnnonce, String>> {
    let channel_id = match check_channel(ctx, guild_id, channel, &draft.mention) {
        Ok(channel_id) => channel_id,
        Err(message) => return Ok(Err(message)),
    };
    let message = Outgoing { content: draft.mention.content(), ..Outgoing::embeds(vec![draft.embed()]) }
        .with_mentions(draft.mention.allowed());
    let sent = match messages::send(ctx, channel_id, &message).await {
        Ok(sent) => sent,
        Err(error) => {
            return match error.downcast_ref::<twilight_http::Error>() {
                Some(http) if is_forbidden(http) => Ok(Err(REFUSED.to_owned())),
                Some(http) if is_not_found(http) => Ok(Err(NO_CHANNEL.to_owned())),
                _ => Err(error),
            };
        }
    };
    let guild = guild_id.to_string();
    let posted = Posted {
        channel_id: &channel_id.to_string(),
        message_id: &sent.id.to_string(),
        author_id: author,
        at: DbTime::now(),
    };
    let saved = service::record(&ctx.db, &guild, draft, &posted).await?;
    ctx.events.publish(&guild, Topic::Annonces);
    Ok(Ok(saved))
}
