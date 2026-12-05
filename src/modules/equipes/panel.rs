//! Panneau des équipes : chargement des données et mise à jour sur place.

use super::{
    config, service,
    views::{self, CycleBoard, CycleView},
};
use crate::{
    context::Ctx,
    discord::{
        messages::{self, Outgoing, parse_id},
        site,
    },
    events::Topic,
    modules::cycle::service as cycles,
};
use anyhow::Result;
use sqlx::SqlitePool;

/// Équipes et réserve de chaque cycle en cours du serveur Discord.
pub async fn boards(db: &SqlitePool, guild: &str) -> Result<Vec<CycleBoard>> {
    let mut boards = Vec::new();
    for cycle in cycles::active(db, guild).await? {
        boards.push(CycleBoard {
            cycle: CycleView::new(&cycle.id, &cycle.server_id, cycle.server_name.as_deref()),
            teams: service::board(db, guild, &cycle.id).await?,
            reserve: service::reserve(db, guild, &cycle.id).await?,
        });
    }
    Ok(boards)
}

/// Cycle déclaré juste avant `cycle_id` sur ce serveur Discord, clos ou non
/// (le nouveau serveur de jeu est souvent déclaré avant le wipe de l'ancien) :
/// ses équipes peuvent être reconduites vers `cycle_id`.
pub async fn previous_cycle(db: &SqlitePool, guild: &str, cycle_id: &str) -> Result<Option<CycleView>> {
    let found: Option<(String, String, Option<String>)> = sqlx::query_as(
        r#"SELECT p."id", p."serverId", p."serverName" FROM "Cycle" p
           JOIN "Cycle" t ON t."guildId" = p."guildId" AND t."id" = ?2
           WHERE p."guildId" = ?1 AND p."id" <> t."id"
             AND (p."createdAt" < t."createdAt" OR (p."createdAt" = t."createdAt" AND p."id" < t."id"))
           ORDER BY p."createdAt" DESC, p."id" DESC LIMIT 1"#,
    )
    .bind(guild)
    .bind(cycle_id)
    .fetch_optional(db)
    .await?;
    Ok(found.map(|(id, server_id, server_name)| CycleView::new(&id, &server_id, server_name.as_deref())))
}

/// Met à jour le panneau des équipes (republié s'il a disparu) et prévient le
/// site. À appeler après tout changement d'équipe, de réserve, de créneau ou
/// de cycle (ouverture, clôture). Les erreurs sont tracées, jamais remontées :
/// l'action qui a précédé a déjà eu lieu.
pub async fn refresh(ctx: &Ctx, guild: &str) {
    ctx.events.publish(guild, Topic::Equipes);
    if let Err(error) = try_refresh(ctx, guild).await {
        tracing::warn!(%guild, ?error, "panneau des équipes : mise à jour impossible");
    }
    // La composition des ops ouvertes suit les équipes.
    crate::modules::ops::publish::refresh_all(ctx, guild).await;
}

async fn try_refresh(ctx: &Ctx, guild: &str) -> Result<()> {
    let settings = config::get(&ctx.db, guild).await?;
    let Some(channel_id) = settings.panel_channel_id.as_deref().and_then(parse_id) else {
        return Ok(());
    };
    let boards = boards(&ctx.db, guild).await?;
    let slots = service::slots(&ctx.db, guild).await?;
    let mut components = views::panel(&boards, &slots);
    site::attach_page(ctx, guild, site::Page::Equipes { equipe: None }, &mut components);
    let known = settings.panel_message_id.as_deref().and_then(parse_id);
    if let Some(message_id) = messages::upsert(ctx, channel_id, known, &Outgoing::components_v2(components)).await? {
        config::set_panel_message(&ctx.db, guild, Some(&message_id.to_string())).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::cycle::service::{NewCycle, Opened, WipeSource};
    use crate::util::time::DbTime;
    use chrono::TimeZone as _;

    fn at(day: u32) -> DbTime {
        DbTime(chrono::Utc.with_ymd_and_hms(2026, 12, day, 18, 0, 0).unwrap())
    }

    async fn declare(db: &SqlitePool, guild: &str, server_id: &str, day: u32) -> String {
        let new = NewCycle {
            guild,
            server_id,
            server_name: None,
            opened_at: at(1),
            wipe_at: at(8),
            source: WipeSource::Computed,
            by: "lead",
        };
        match cycles::open(db, new, at(day)).await.unwrap() {
            Opened::New(cycle) | Opened::Already(cycle) => cycle.id,
        }
    }

    #[tokio::test]
    async fn teams_are_renewed_from_the_cycle_declared_just_before() {
        let dir = std::env::temp_dir().join(format!("equipes-panel-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        let oldest = declare(&db, "g1", "EU-0 1000", 1).await;
        let old = declare(&db, "g1", "EU-0 1810", 2).await;
        cycles::close(&db, "g1", &oldest, at(3)).await.unwrap();
        // Le nouveau serveur est déclaré avant le wipe de l'ancien, encore en cours.
        let next = declare(&db, "g1", "EU-0 2000", 4).await;
        declare(&db, "g2", "EU-0 3000", 5).await;

        let label = |found: Option<CycleView>| found.map(|cycle| cycle.label);
        assert_eq!(label(previous_cycle(&db, "g1", &next).await.unwrap()), Some("EU-0 1810".to_owned()));
        assert_eq!(label(previous_cycle(&db, "g1", &old).await.unwrap()), Some("EU-0 1000".to_owned()));
        assert_eq!(previous_cycle(&db, "g1", &oldest).await.unwrap(), None);
        // Borné au serveur Discord.
        assert_eq!(previous_cycle(&db, "g2", &next).await.unwrap(), None);

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
