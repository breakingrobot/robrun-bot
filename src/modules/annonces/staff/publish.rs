//! Publication d'une annonce du staff, partagée par `/annonces publier` et le
//! site : salon vérifié dans le cache (l'auteur doit le voir et pouvoir pinguer
//! la mention choisie, le bot doit pouvoir y écrire), envoi, historique, direct
//! du site. Le journal reste à l'appelant (auteur Discord ou site).

use super::{
    Draft, Mention, NO_CHANNEL, author_problem, channel_problem,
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
        marker::{ChannelMarker, GuildMarker, UserMarker},
    },
};

const REFUSED: &str = "Discord a refusé la publication : vérifie que le bot peut écrire et intégrer des liens dans \
                       ce salon, puis réessaie.";

/// Salon où publier : du serveur, textuel ou d'annonces, que l'auteur voit
/// (et où il peut pinguer la mention choisie), où le bot peut écrire (et
/// pinguer). Sinon, ce qui ne va pas.
pub fn check_channel(
    ctx: &Ctx,
    guild_id: Id<GuildMarker>,
    channel: &str,
    mention: &Mention,
    author: Id<UserMarker>,
) -> Result<Id<ChannelMarker>, String> {
    let channel_id = channel.trim().parse::<Id<ChannelMarker>>().map_err(|_| NO_CHANNEL.to_owned())?;
    let known = ctx.cache.channel(channel_id).is_some_and(|c| {
        c.guild_id == Some(guild_id) && matches!(c.kind, ChannelType::GuildText | ChannelType::GuildAnnouncement)
    });
    if !known {
        return Err(NO_CHANNEL.to_owned());
    }
    let role_mentionable = match mention {
        Mention::Role(role_id) => match ctx.cache.role(*role_id) {
            Some(role) if role.guild_id() == guild_id => role.resource().mentionable,
            _ => return Err("Rôle introuvable sur ce serveur : choisis-le dans la liste.".to_owned()),
        },
        _ => false,
    };
    let permissions = ctx.cache.permissions();
    // L'auteur d'abord : un salon qu'il ne voit pas reste « introuvable », quels que soient les droits du bot.
    let author_perms = permissions.in_channel(author, channel_id).ok();
    let bot_perms = permissions.in_channel(ctx.bot_user_id, channel_id).unwrap_or(Permissions::empty());
    match author_problem(author_perms, mention, role_mentionable)
        .or_else(|| channel_problem(bot_perms, mention, role_mentionable))
    {
        Some(problem) => Err(problem.to_owned()),
        None => Ok(channel_id),
    }
}

/// Publie l'annonce au nom du bot et la garde dans l'historique. `Err(message)`
/// pour ce que l'auteur peut corriger (salon, droits). Une fois le message
/// envoyé, l'annonce est publiée quoi qu'il arrive à l'historique.
pub async fn publish(
    ctx: &Ctx,
    guild_id: Id<GuildMarker>,
    channel: &str,
    draft: &Draft,
    author: Id<UserMarker>,
) -> Result<Result<StaffAnnonce, String>> {
    let channel_id = match check_channel(ctx, guild_id, channel, &draft.mention, author) {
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
    let (channel, message) = (channel_id.to_string(), sent.id.to_string());
    Ok(Ok(finish(ctx, guild_id, &channel, &message, draft, &author.to_string()).await))
}

/// Après l'envoi : historique (un échec est tracé, jamais remonté : le message
/// est déjà dans le salon) et direct du site.
pub async fn finish(
    ctx: &Ctx,
    guild_id: Id<GuildMarker>,
    channel_id: &str,
    message_id: &str,
    draft: &Draft,
    author: &str,
) -> StaffAnnonce {
    let guild = guild_id.to_string();
    let posted = Posted { channel_id, message_id, author_id: author, at: DbTime::now() };
    let annonce = StaffAnnonce::new(&guild, draft, &posted);
    if let Err(error) = service::insert(&ctx.db, &annonce).await {
        tracing::error!(%guild, channel = %channel_id, message = %message_id, ?error, "annonce du staff publiée, mais absente de l'historique");
    }
    ctx.events.publish(&guild, Topic::Annonces);
    annonce
}
