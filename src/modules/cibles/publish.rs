//! Publication des cibles de raid sur Discord : fiche de chaque cible (un fil
//! du forum, captures jointes), panneau du forum, verrouillage au wipe,
//! téléchargement des captures. Les erreurs Discord sont tracées sans faire
//! échouer l'action qui a précédé.

use super::{
    MAX_CAPTURE_BYTES, Posted, capture_name, config,
    service::{self, Cible},
    thread_title,
    views::{self, Listed},
};
use crate::{
    context::Ctx,
    discord::{
        messages::{self, Mentions, Outgoing, is_not_found, parse_id},
        site,
    },
    events::Topic,
};
use anyhow::{Result, bail};
use twilight_model::{
    channel::{message::MessageFlags, thread::AutoArchiveDuration},
    http::attachment::Attachment,
    id::{Id, marker::ChannelMarker},
};

/// Adresse du fil d'une cible.
pub fn link(cible: &Cible) -> Option<String> {
    cible.thread_id.as_ref().map(|thread| format!("https://discord.com/channels/{}/{thread}", cible.guild_id))
}

/// Lien vers le message de l'op née de la cible, s'il est publié.
async fn op_link(ctx: &Ctx, cible: &Cible) -> Result<Option<String>> {
    let Some(op_id) = &cible.op_id else { return Ok(None) };
    let Some(op) = crate::modules::ops::service::get(&ctx.db, &cible.guild_id, op_id).await? else { return Ok(None) };
    crate::modules::ops::publish::link(ctx, &op).await
}

/// Texte et boutons de la fiche.
async fn render(ctx: &Ctx, cible: &Cible) -> Result<(String, Vec<twilight_model::channel::message::Component>)> {
    let votes = service::voters(&ctx.db, &cible.guild_id, &cible.id).await?.len();
    let text = views::card_text(cible, votes, op_link(ctx, cible).await?.as_deref());
    let button = parse_id(&cible.guild_id)
        .and_then(|guild_id| site::button(ctx, guild_id, site::Page::Cibles { cible: Some(&cible.id) }));
    Ok((text, views::card_components(cible, votes, button)))
}

/// Ouvre la fiche d'une nouvelle cible dans le forum, captures jointes. Un refus de Discord est tracé et
/// rendu comme [`Posted::Failed`] : la cible reste enregistrée.
pub async fn post_card(ctx: &Ctx, cible: &Cible, captures: &[(&str, Vec<u8>)]) -> Result<Posted> {
    let Some(forum) = config::get(&ctx.db, &cible.guild_id).await?.forum_id.as_deref().and_then(parse_id) else {
        return Ok(Posted::NoForum);
    };
    match try_post_card(ctx, cible, captures, forum).await {
        Ok(link) => Ok(Posted::Card(link)),
        Err(error) => {
            tracing::warn!(guild = %cible.guild_id, cible = %cible.id, ?error, "fiche de cible : publication impossible");
            Ok(Posted::Failed { forum: forum.to_string() })
        }
    }
}

async fn try_post_card(
    ctx: &Ctx,
    cible: &Cible,
    captures: &[(&str, Vec<u8>)],
    forum: Id<ChannelMarker>,
) -> Result<String> {
    let (text, components) = render(ctx, cible).await?;
    let files: Vec<Attachment> = (1_u64..)
        .zip(captures)
        .map(|(position, (kind, data))| {
            let name = capture_name(usize::try_from(position).unwrap_or(1), kind);
            Attachment::from_bytes(name, data.clone(), position)
        })
        .collect();
    let title = thread_title(&cible.name, cible.district, cible.colony, false);
    // Nom, clan et notes sont saisis par les membres : aucune mention (ni « @everyone », ni l'auteur).
    let silent = Mentions::None.to_allowed();
    let post = ctx
        .http
        .create_forum_thread(forum, &title)
        .auto_archive_duration(AutoArchiveDuration::Week)
        .message()
        .allowed_mentions(Some(&silent))
        .content(&text)
        .attachments(&files)
        .components(&components)
        .await?
        .model()
        .await?;
    let thread = post.channel.id.to_string();
    service::set_thread(&ctx.db, &cible.guild_id, &cible.id, &thread).await?;
    Ok(format!("https://discord.com/channels/{}/{thread}", cible.guild_id))
}

/// Remet à jour la fiche, son titre, le panneau et le site.
pub async fn refresh(ctx: &Ctx, guild: &str, id: &str) {
    ctx.events.publish(guild, Topic::Cibles);
    if let Err(error) = try_refresh_card(ctx, guild, id).await {
        tracing::warn!(%guild, cible = %id, ?error, "fiche de cible : mise à jour impossible");
    }
    refresh_panel(ctx, guild).await;
}

/// Remet à jour plusieurs fiches d'un serveur, puis une seule fois le panneau et le site.
pub async fn refresh_many(ctx: &Ctx, guild: &str, ids: &[String]) {
    for id in ids {
        if let Err(error) = try_refresh_card(ctx, guild, id).await {
            tracing::warn!(%guild, cible = %id, ?error, "fiche de cible : mise à jour impossible");
        }
    }
    refresh_panel(ctx, guild).await;
}

/// Désarchive un fil : un fil inactif une semaine s'archive seul, et un message d'un fil archivé ne se modifie
/// pas. `false` si le fil n'existe plus. Rien n'est envoyé si le cache voit le fil ouvert.
async fn reopen(ctx: &Ctx, thread: Id<ChannelMarker>) -> Result<bool> {
    let open = ctx
        .cache
        .channel(thread)
        .is_some_and(|cached| !cached.thread_metadata.as_ref().is_some_and(|meta| meta.archived));
    if open {
        return Ok(true);
    }
    match ctx.http.update_thread(thread).archived(false).await {
        Ok(_) => Ok(true),
        Err(error) if is_not_found(&error) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

/// Attente au-delà de laquelle un renommage est abandonné : après un refus (deux renommages par dix minutes),
/// twilight attendrait la fin de la limite avant de réessayer, et la réponse avec lui.
const RENAME_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// Renomme le fil s'il le faut (le cache dit son nom actuel). Un échec est tracé sans rien bloquer : le prochain
/// rafraîchissement réessaie.
async fn rename(ctx: &Ctx, thread: Id<ChannelMarker>, title: &str) {
    if ctx.cache.channel(thread).is_some_and(|cached| cached.name.as_deref() == Some(title)) {
        return;
    }
    match tokio::time::timeout(RENAME_WAIT, ctx.http.update_thread(thread).name(title).into_future()).await {
        Ok(Ok(_)) => {}
        Ok(Err(error)) => tracing::warn!(%thread, %error, "fiche de cible : renommage impossible"),
        Err(_) => tracing::info!(%thread, "fiche de cible : renommage reporté (limite de Discord)"),
    }
}

async fn try_refresh_card(ctx: &Ctx, guild: &str, id: &str) -> Result<()> {
    let Some(cible) = service::get(&ctx.db, guild, id).await? else { return Ok(()) };
    let Some(thread) = cible.thread_id.as_deref().and_then(parse_id::<ChannelMarker>) else { return Ok(()) };
    let (text, components) = render(ctx, &cible).await?;
    if !reopen(ctx, thread).await? {
        // Fiche supprimée à la main : la cible reste sur le site.
        return Ok(());
    }
    // Le premier message d'un fil de forum porte l'identifiant du fil.
    let edited = messages::edit(ctx, thread, thread.cast(), &Outgoing::text(text).with_components(components)).await;
    if let Err(error) = edited {
        if error.downcast_ref::<twilight_http::Error>().is_some_and(is_not_found) {
            return Ok(());
        }
        return Err(error);
    }
    // Après le contenu : un renommage refusé n'empêche pas la fiche d'être à jour.
    rename(ctx, thread, &thread_title(&cible.name, cible.district, cible.colony, !cible.is_open())).await;
    if !cible.is_open() {
        // Close au wipe : fil archivé et verrouillé, l'historique reste lisible.
        ctx.http.update_thread(thread).archived(true).locked(true).await?;
    }
    Ok(())
}

/// Met à jour le panneau du forum (republié s'il a disparu) et le site.
pub async fn refresh_panel(ctx: &Ctx, guild: &str) {
    ctx.events.publish(guild, Topic::Cibles);
    if let Err(error) = try_refresh_panel(ctx, guild).await {
        tracing::warn!(%guild, ?error, "panneau des cibles : mise à jour impossible");
    }
}

async fn try_refresh_panel(ctx: &Ctx, guild: &str) -> Result<()> {
    let settings = config::get(&ctx.db, guild).await?;
    let Some(forum) = settings.forum_id.as_deref().and_then(parse_id::<ChannelMarker>) else { return Ok(()) };
    let listed = service::list(&ctx.db, guild, 100).await?;
    let open: Vec<Listed<'_>> = listed
        .iter()
        .filter(|entry| entry.cible.is_open())
        .map(|entry| Listed { cible: &entry.cible, votes: entry.votes, link: link(&entry.cible) })
        .collect();
    let mut components = views::panel(&open);
    site::attach_page(ctx, guild, site::Page::Cibles { cible: None }, &mut components);
    let outgoing = Outgoing::components_v2(components);
    if let Some(thread) = settings.panel_thread_id.as_deref().and_then(parse_id::<ChannelMarker>)
        && reopen(ctx, thread).await?
    {
        match messages::edit(ctx, thread, thread.cast(), &outgoing).await {
            Ok(_) => return Ok(()),
            Err(error) if error.downcast_ref::<twilight_http::Error>().is_some_and(is_not_found) => {}
            Err(error) => return Err(error),
        }
    }
    let silent = Mentions::None.to_allowed();
    let post = ctx
        .http
        .create_forum_thread(forum, "🎯 Cibles de raid : mode d'emploi")
        .auto_archive_duration(AutoArchiveDuration::Week)
        .message()
        .allowed_mentions(Some(&silent))
        .flags(MessageFlags::IS_COMPONENTS_V2)
        .components(&outgoing.components)
        .await?
        .model()
        .await?;
    config::set_panel_thread(&ctx.db, guild, &post.channel.id.to_string()).await?;
    Ok(())
}

/// Télécharge une capture envoyée sur Discord (taille déjà vérifiée, revérifiée ici).
pub async fn download(url: &str) -> Result<Vec<u8>> {
    let response = crate::util::http::client()
        .get(url)
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await?
        .error_for_status()?;
    let bytes = response.bytes().await?;
    if bytes.len() as u64 > MAX_CAPTURE_BYTES {
        bail!("capture de {} octets, au-delà de la limite", bytes.len());
    }
    Ok(bytes.to_vec())
}
