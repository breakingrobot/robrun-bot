//! Publication des ops sur Discord : message de chaque op (et son fil),
//! panneau du salon des ops, vocal d'op. Les erreurs Discord sont tracées sans
//! faire échouer l'action qui a précédé.

use super::{
    Publication, Status,
    compose::{Composition, compose},
    config,
    service::{self, Op, Response},
    views::{self, Listed, OpCard},
};
use crate::{
    context::Ctx,
    discord::{
        messages::{self, Outgoing, is_not_found, parse_id},
        site,
    },
    events::Topic,
    modules::{
        cycle::{panel::server_label, service as cycles},
        equipes::service as equipes,
    },
    util::{format::truncate, time::DbTime},
};
use anyhow::Result;
use std::collections::HashMap;
use twilight_model::{channel::ChannelType, id::marker::ChannelMarker};

/// Données d'affichage d'une op : réponses, composition (si elle suit un
/// cycle encore en cours) et serveur de jeu.
pub struct Loaded {
    pub responses: Vec<Response>,
    pub composition: Option<Composition>,
    pub cycle_label: Option<String>,
}

pub async fn load(ctx: &Ctx, op: &Op) -> Result<Loaded> {
    let db = &ctx.db;
    let responses = service::responses(db, &op.guild_id, &op.id).await?;
    let cycle = match &op.cycle_id {
        Some(id) => cycles::active(db, &op.guild_id).await?.into_iter().find(|c| &c.id == id),
        None => None,
    };
    let Some(cycle) = cycle else {
        return Ok(Loaded { responses, composition: None, cycle_label: None });
    };
    let teams = equipes::board(db, &op.guild_id, &cycle.id).await?;
    let reserve = equipes::reserve(db, &op.guild_id, &cycle.id).await?;
    let map: HashMap<String, Status> = responses.iter().map(|r| (r.user_id.clone(), r.status)).collect();
    let order: Vec<String> = responses.iter().map(|r| r.user_id.clone()).collect();
    let composition = compose(&teams, &reserve, &map, &order, op.size);
    Ok(Loaded {
        responses,
        composition: Some(composition),
        cycle_label: Some(server_label(&cycle.server_id, cycle.server_name.as_deref())),
    })
}

/// Message complet d'une op, bouton « Ouvrir sur le site » compris.
pub async fn render(ctx: &Ctx, op: &Op) -> Result<Vec<twilight_model::channel::message::Component>> {
    let loaded = load(ctx, op).await?;
    let card = OpCard {
        op,
        responses: &loaded.responses,
        composition: loaded.composition.as_ref(),
        cycle_label: loaded.cycle_label.as_deref(),
        now: DbTime::now(),
    };
    let mut components = views::op_message(&card);
    // « Ouvrir sur le site », et l'écran de guerre tant que l'op est ouverte.
    if let Some(guild_id) = parse_id(&op.guild_id) {
        let links = crate::modules::guerre::op_links(crate::web::auth::public_url(ctx), guild_id, &op.id, op.is_open());
        site::attach_row(&mut components, links);
    }
    Ok(components)
}

/// Publie une op toute neuve dans le salon des ops, avec son fil de discussion.
/// `NoChannel` si aucun salon n'est réglé ; une erreur si Discord refuse.
pub async fn publish_new(ctx: &Ctx, op: &Op) -> Result<Publication> {
    let settings = config::get(&ctx.db, &op.guild_id).await?;
    let Some(channel_id) = settings.channel_id.as_deref().and_then(parse_id::<ChannelMarker>) else {
        return Ok(Publication::NoChannel);
    };
    let message = messages::send(ctx, channel_id, &Outgoing::components_v2(render(ctx, op).await?)).await?;
    let name = truncate(&views::op_title(op), 100);
    let thread = match ctx.http.create_thread_from_message(channel_id, message.id, &name).await {
        Ok(response) => Some(response.model().await?.id.to_string()),
        Err(error) => {
            tracing::warn!(%channel_id, %error, "fil de l'op : création impossible");
            None
        }
    };
    service::set_message(&ctx.db, &op.guild_id, &op.id, &message.id.to_string(), thread.as_deref()).await?;
    Ok(Publication::Done)
}

/// Remet à jour le message d'une op, le panneau et le site.
pub async fn refresh(ctx: &Ctx, guild: &str, op_id: &str) {
    ctx.events.publish(guild, Topic::Ops);
    if let Err(error) = try_refresh_op(ctx, guild, op_id).await {
        tracing::warn!(%guild, %op_id, ?error, "message de l'op : mise à jour impossible");
    }
    refresh_panel(ctx, guild).await;
}

/// Remet à jour toutes les ops ouvertes (absence déclarée, équipes changées).
pub async fn refresh_all(ctx: &Ctx, guild: &str) {
    ctx.events.publish(guild, Topic::Ops);
    match service::open(&ctx.db, guild).await {
        Ok(ops) => {
            for op in ops {
                if let Err(error) = try_refresh_op(ctx, guild, &op.id).await {
                    tracing::warn!(%guild, op_id = %op.id, ?error, "message de l'op : mise à jour impossible");
                }
            }
        }
        Err(error) => tracing::warn!(%guild, ?error, "ops : lecture impossible"),
    }
    refresh_panel(ctx, guild).await;
}

async fn try_refresh_op(ctx: &Ctx, guild: &str, op_id: &str) -> Result<()> {
    let Some(op) = service::get(&ctx.db, guild, op_id).await? else { return Ok(()) };
    let settings = config::get(&ctx.db, guild).await?;
    let (Some(channel_id), Some(message_id)) = (
        settings.channel_id.as_deref().and_then(parse_id::<ChannelMarker>),
        op.message_id.as_deref().and_then(parse_id),
    ) else {
        return Ok(());
    };
    let outgoing = Outgoing::components_v2(render(ctx, &op).await?);
    match messages::edit(ctx, channel_id, message_id, &outgoing).await {
        Ok(_) => Ok(()),
        // Message supprimé à la main : l'op reste consultable sur le site et le panneau.
        Err(error) if error.downcast_ref::<twilight_http::Error>().is_some_and(is_not_found) => Ok(()),
        Err(error) => Err(error),
    }
}

/// Met à jour le panneau des ops (republié s'il a disparu).
pub async fn refresh_panel(ctx: &Ctx, guild: &str) {
    if let Err(error) = try_refresh_panel(ctx, guild).await {
        tracing::warn!(%guild, ?error, "panneau des ops : mise à jour impossible");
    }
}

async fn try_refresh_panel(ctx: &Ctx, guild: &str) -> Result<()> {
    let settings = config::get(&ctx.db, guild).await?;
    let Some(channel_id) = settings.channel_id.as_deref().and_then(parse_id::<ChannelMarker>) else {
        return Ok(());
    };
    let ops = service::open(&ctx.db, guild).await?;
    let mut all_responses = Vec::with_capacity(ops.len());
    for op in &ops {
        all_responses.push(service::responses(&ctx.db, guild, &op.id).await?);
    }
    let channel = channel_id.to_string();
    let listed: Vec<Listed<'_>> = ops
        .iter()
        .zip(&all_responses)
        .map(|(op, responses)| Listed {
            op,
            responses,
            link: op.message_id.as_deref().map(|message| views::message_link(guild, &channel, message)),
        })
        .collect();
    let mut components = views::panel(&listed);
    site::attach_page(ctx, guild, site::Page::Ops, &mut components);
    let known = settings.panel_message_id.as_deref().and_then(parse_id);
    if let Some(message_id) = messages::upsert(ctx, channel_id, known, &Outgoing::components_v2(components)).await? {
        config::set_panel_message(&ctx.db, guild, &message_id.to_string()).await?;
    }
    Ok(())
}

/// Envoie un message dans le fil de l'op (ou, sans fil, dans le salon des ops).
pub async fn post_in_thread(ctx: &Ctx, op: &Op, message: &Outgoing) -> Result<()> {
    let target = match op.thread_id.as_deref().and_then(parse_id::<ChannelMarker>) {
        Some(thread) => Some(thread),
        None => config::get(&ctx.db, &op.guild_id).await?.channel_id.as_deref().and_then(parse_id),
    };
    if let Some(channel_id) = target {
        messages::send(ctx, channel_id, message).await?;
    }
    Ok(())
}

/// Crée le vocal d'op dans la catégorie réglée ; `None` sans catégorie.
pub async fn open_voice(ctx: &Ctx, op: &Op) -> Result<Option<String>> {
    let settings = config::get(&ctx.db, &op.guild_id).await?;
    let (Some(guild_id), Some(category)) =
        (parse_id(&op.guild_id), settings.voice_category_id.as_deref().and_then(parse_id::<ChannelMarker>))
    else {
        return Ok(None);
    };
    let name = truncate(&format!("🔊 {}", views::op_title(op)), 100);
    let channel =
        ctx.http.create_guild_channel(guild_id, &name).kind(ChannelType::GuildVoice).parent_id(category).await?;
    Ok(Some(channel.model().await?.id.to_string()))
}

/// Supprime le vocal d'op ; un salon déjà disparu compte comme supprimé.
pub async fn drop_voice(ctx: &Ctx, channel: &str) -> bool {
    let Some(channel_id) = parse_id::<ChannelMarker>(channel) else { return true };
    match ctx.http.delete_channel(channel_id).await {
        Ok(_) => true,
        Err(error) if is_not_found(&error) => true,
        Err(error) => {
            tracing::warn!(%channel_id, %error, "vocal d'op : suppression impossible");
            false
        }
    }
}

/// Lien vers le message d'une op publiée.
pub async fn link(ctx: &Ctx, op: &Op) -> Result<Option<String>> {
    let channel = config::get(&ctx.db, &op.guild_id).await?.channel_id;
    Ok(match (channel, &op.message_id) {
        (Some(channel), Some(message)) => Some(views::message_link(&op.guild_id, &channel, message)),
        _ => None,
    })
}
