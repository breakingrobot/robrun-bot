//! Parcours partagés par Discord, le site et la tâche de fond : relevé des
//! annonces Steam et publication, résumé d'un Lead.

use super::{
    config, parse_summary, publish,
    service::{self, Annonce},
    source::{self, Item},
};
use crate::{context::Ctx, events::Topic, modules::steam::APP_ID, util::time::DbTime};
use anyhow::Result;
use tokio::sync::Mutex;

pub const NO_ANNONCE: &str = "Annonce introuvable : choisis-la dans la liste de `/annonces resume`.";
pub const NO_CHANNEL: &str = "Aucun salon d'annonces n'est réglé : un admin le règle avec `/config annonces salon:#…`.";

/// Un relevé à la fois : la tâche de fond et `/annonces verifier` ne se marchent pas dessus.
static SYNC: Mutex<()> = Mutex::const_new(());

/// Bilan d'un relevé pour un serveur.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Synced {
    /// Annonces découvertes.
    pub added: usize,
    /// Annonces publiées dans le salon.
    pub published: usize,
}

/// Enregistre les annonces relevées pour un serveur et publie celles en attente.
async fn sync_guild(ctx: &Ctx, guild: &str, items: &[Item], now: DbTime) -> Result<Synced> {
    let settings = config::get(&ctx.db, guild).await?;
    let (Some(channel), Some(enabled_at)) = (settings.channel_id, settings.enabled_at) else {
        return Ok(Synced::default());
    };
    let added = service::record(&ctx.db, guild, items, enabled_at, now).await?;
    let mut published = 0;
    for annonce in service::pending(&ctx.db, guild, enabled_at, now).await? {
        match publish::post(ctx, &annonce, &channel).await {
            Ok(true) => published += 1,
            Ok(false) => {}
            Err(error) => {
                tracing::warn!(%guild, annonce = %annonce.id, ?error, "annonce : publication impossible, retentée plus tard");
            }
        }
    }
    if added > 0 || published > 0 {
        ctx.events.publish(guild, Topic::Annonces);
    }
    Ok(Synced { added, published })
}

/// Relève les annonces Steam (un seul appel) pour tous les serveurs réglés.
pub async fn sync_all(ctx: &Ctx) -> Result<()> {
    let guilds = config::enabled_everywhere(&ctx.db).await?;
    if guilds.is_empty() {
        return Ok(());
    }
    let items = source::fetch(APP_ID).await?;
    let _running = SYNC.lock().await;
    for (guild, _) in guilds {
        if let Err(error) = sync_guild(ctx, &guild, &items, DbTime::now()).await {
            tracing::warn!(%guild, ?error, "annonces : relevé impossible");
        }
    }
    Ok(())
}

/// Relève tout de suite les annonces d'un serveur (`/annonces verifier`, réglage du salon).
pub async fn sync_now(ctx: &Ctx, guild: &str) -> Result<Synced> {
    let items = source::fetch(APP_ID).await?;
    let _running = SYNC.lock().await;
    sync_guild(ctx, guild, &items, DbTime::now()).await
}

/// Pose ou retire (texte vide) le résumé d'une annonce ; le message suit.
pub async fn summarize(ctx: &Ctx, guild: &str, id: &str, raw: &str, by: &str) -> Result<Result<Annonce, String>> {
    let summary = match parse_summary(raw) {
        Ok(summary) => summary,
        Err(message) => return Ok(Err(message)),
    };
    let Some(annonce) = service::set_summary(&ctx.db, guild, id.trim(), summary.as_deref(), by, DbTime::now()).await?
    else {
        return Ok(Err(NO_ANNONCE.to_owned()));
    };
    publish::refresh(ctx, &annonce).await;
    Ok(Ok(annonce))
}
