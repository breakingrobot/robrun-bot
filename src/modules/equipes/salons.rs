//! Vocal privé (3 places) et fil privé de chaque équipe : droits calculés à
//! partir des membres, identifiants gardés dans `Team`, nettoyage des équipes
//! dont le cycle est clos.

use super::{
    config,
    service::{self, Member, Team},
};
use crate::{
    context::Ctx,
    discord::messages::{is_not_found, parse_id},
};
use anyhow::Result;
use sqlx::SqlitePool;
use twilight_model::{
    channel::{
        ChannelType,
        permission_overwrite::{PermissionOverwrite, PermissionOverwriteType},
    },
    guild::Permissions,
    id::{
        Id,
        marker::{ChannelMarker, GuildMarker, UserMarker},
    },
};

/// Places du vocal d'équipe : la taille d'un trio en jeu.
pub const VOICE_LIMIT: u16 = 3;

/// Ce qu'un membre de l'équipe peut faire dans son vocal.
fn member_allow() -> Permissions {
    Permissions::VIEW_CHANNEL | Permissions::CONNECT | Permissions::SPEAK | Permissions::STREAM | Permissions::USE_VAD
}

/// Ce dont le bot a besoin pour gérer le vocal.
fn bot_allow() -> Permissions {
    Permissions::VIEW_CHANNEL | Permissions::CONNECT | Permissions::MANAGE_CHANNELS | Permissions::MOVE_MEMBERS
}

/// Membres de l'équipe, sans doublon ni identifiant illisible.
fn member_ids(members: &[Member]) -> Vec<Id<UserMarker>> {
    let mut ids: Vec<Id<UserMarker>> = members.iter().filter_map(|m| m.user_id.parse().ok()).collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// Droits du vocal d'équipe : fermé à tous (`@everyone`), ouvert aux membres
/// de l'équipe (titulaires et remplaçants) et au bot.
pub fn voice_overwrites(
    guild_id: Id<GuildMarker>,
    bot_id: Id<UserMarker>,
    members: &[Member],
) -> Vec<PermissionOverwrite> {
    let mut overwrites = vec![
        PermissionOverwrite {
            allow: Permissions::empty(),
            deny: Permissions::VIEW_CHANNEL | Permissions::CONNECT,
            id: guild_id.cast(),
            kind: PermissionOverwriteType::Role,
        },
        PermissionOverwrite {
            allow: bot_allow(),
            deny: Permissions::empty(),
            id: bot_id.cast(),
            kind: PermissionOverwriteType::Member,
        },
    ];
    overwrites.extend(member_ids(members).into_iter().filter(|id| *id != bot_id).map(|id| PermissionOverwrite {
        allow: member_allow(),
        deny: Permissions::empty(),
        id: id.cast(),
        kind: PermissionOverwriteType::Member,
    }));
    overwrites
}

/// Changements de membres d'un fil privé : (à ajouter, à retirer). Le bot reste.
pub fn thread_changes(
    current: &[Id<UserMarker>],
    members: &[Member],
    bot_id: Id<UserMarker>,
) -> (Vec<Id<UserMarker>>, Vec<Id<UserMarker>>) {
    let wanted = member_ids(members);
    let add = wanted.iter().copied().filter(|id| !current.contains(id)).collect();
    let mut remove: Vec<Id<UserMarker>> =
        current.iter().copied().filter(|id| *id != bot_id && !wanted.contains(id)).collect();
    remove.sort_unstable();
    remove.dedup();
    (add, remove)
}

/// Nom du vocal et du fil d'une équipe.
pub fn channel_name(team_name: &str) -> String {
    format!("🔊 {team_name}")
}

/// Note les salons d'une équipe (`None` : pas ou plus de salon).
pub async fn set_channels(
    db: &SqlitePool,
    guild: &str,
    team_id: &str,
    voice: Option<&str>,
    thread: Option<&str>,
) -> Result<()> {
    sqlx::query(r#"UPDATE "Team" SET "voiceChannelId" = ?, "threadId" = ? WHERE "guildId" = ? AND "id" = ?"#)
        .bind(voice)
        .bind(thread)
        .bind(guild)
        .bind(team_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Équipes de cycles clos qui ont encore un vocal ou un fil, tous serveurs
/// Discord confondus (balayage périodique ; chaque écriture qui suit est
/// bornée au serveur rendu) : (serveur, équipe sans ses membres).
pub async fn closed_with_channels(db: &SqlitePool) -> Result<Vec<(String, Team)>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        #[sqlx(rename = "guildId")]
        guild_id: String,
        #[sqlx(flatten)]
        team: Team,
    }
    let rows: Vec<Row> = sqlx::query_as(
        r#"SELECT t."guildId", t."id", t."cycleId", t."name", t."color", t."captainId", t."voiceChannelId", t."threadId"
           FROM "Team" t JOIN "Cycle" c ON c."id" = t."cycleId" AND c."guildId" = t."guildId"
           WHERE c."closedAt" IS NOT NULL AND (t."voiceChannelId" IS NOT NULL OR t."threadId" IS NOT NULL)
           ORDER BY t."guildId", t."createdAt", t."id""#,
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|row| (row.guild_id, row.team)).collect())
}

/// Crée ou met à jour le vocal et le fil d'une équipe d'après ses membres
/// (droits, nom). Sans catégorie ou salon réglé, rien n'est créé. Les erreurs
/// sont tracées : l'équipe existe déjà, ses salons suivront au prochain changement.
pub async fn sync(ctx: &Ctx, guild: &str, team_id: &str) {
    if let Err(error) = try_sync(ctx, guild, team_id).await {
        tracing::warn!(%guild, %team_id, ?error, "salons d'équipe : mise à jour impossible");
    }
}

async fn try_sync(ctx: &Ctx, guild: &str, team_id: &str) -> Result<()> {
    let Some(guild_id) = parse_id::<GuildMarker>(guild) else {
        return Ok(());
    };
    let Some(team) = service::team(&ctx.db, guild, team_id).await? else {
        return Ok(());
    };
    let settings = config::get(&ctx.db, guild).await?;
    let name = channel_name(&team.name);
    let voice = sync_voice(ctx, guild_id, &team, &name, settings.voice_category_id.as_deref()).await?;
    let thread = sync_thread(ctx, &team, &name, settings.thread_channel_id.as_deref()).await?;
    if voice != team.voice_channel_id || thread != team.thread_id {
        set_channels(&ctx.db, guild, team_id, voice.as_deref(), thread.as_deref()).await?;
    }
    Ok(())
}

/// Vocal de l'équipe après mise à jour : l'existant, un nouveau, ou aucun.
async fn sync_voice(
    ctx: &Ctx,
    guild_id: Id<GuildMarker>,
    team: &Team,
    name: &str,
    category: Option<&str>,
) -> Result<Option<String>> {
    let overwrites = voice_overwrites(guild_id, ctx.bot_user_id, &team.members);
    if let Some(channel_id) = team.voice_channel_id.as_deref().and_then(parse_id::<ChannelMarker>) {
        let update = ctx.http.update_channel(channel_id).name(name).user_limit(VOICE_LIMIT);
        match update.permission_overwrites(&overwrites).await {
            Ok(_) => return Ok(team.voice_channel_id.clone()),
            // Supprimé à la main : il est recréé ci-dessous.
            Err(error) if is_not_found(&error) => {}
            Err(error) => return Err(error.into()),
        }
    }
    let Some(category) = category.and_then(parse_id::<ChannelMarker>) else {
        return Ok(None);
    };
    let created = ctx
        .http
        .create_guild_channel(guild_id, name)
        .kind(ChannelType::GuildVoice)
        .parent_id(category)
        .user_limit(VOICE_LIMIT)
        .permission_overwrites(&overwrites)
        .await?
        .model()
        .await?;
    Ok(Some(created.id.to_string()))
}

/// Fil de l'équipe après mise à jour : l'existant, un nouveau, ou aucun.
async fn sync_thread(ctx: &Ctx, team: &Team, name: &str, parent: Option<&str>) -> Result<Option<String>> {
    if let Some(thread_id) = team.thread_id.as_deref().and_then(parse_id::<ChannelMarker>) {
        match ctx.http.update_thread(thread_id).name(name).archived(false).await {
            Ok(_) => {
                let current: Vec<Id<UserMarker>> = ctx
                    .http
                    .thread_members(thread_id)
                    .await?
                    .models()
                    .await?
                    .into_iter()
                    .filter_map(|member| member.user_id)
                    .collect();
                let (add, remove) = thread_changes(&current, &team.members, ctx.bot_user_id);
                apply_thread_members(ctx, thread_id, &add, &remove).await;
                return Ok(team.thread_id.clone());
            }
            Err(error) if is_not_found(&error) => {}
            Err(error) => return Err(error.into()),
        }
    }
    let Some(parent) = parent.and_then(parse_id::<ChannelMarker>) else {
        return Ok(None);
    };
    let thread =
        ctx.http.create_thread(parent, name, ChannelType::PrivateThread).invitable(false).await?.model().await?;
    let (add, _) = thread_changes(&[], &team.members, ctx.bot_user_id);
    apply_thread_members(ctx, thread.id, &add, &[]).await;
    Ok(Some(thread.id.to_string()))
}

/// Ajoute et retire des membres d'un fil ; un échec n'arrête pas les autres.
async fn apply_thread_members(
    ctx: &Ctx,
    thread_id: Id<ChannelMarker>,
    add: &[Id<UserMarker>],
    remove: &[Id<UserMarker>],
) {
    for user_id in add {
        if let Err(error) = ctx.http.add_thread_member(thread_id, *user_id).await {
            tracing::debug!(%thread_id, %user_id, %error, "ajout au fil d'équipe impossible");
        }
    }
    for user_id in remove {
        if let Err(error) = ctx.http.remove_thread_member(thread_id, *user_id).await {
            tracing::debug!(%thread_id, %user_id, %error, "retrait du fil d'équipe impossible");
        }
    }
}

/// Supprime un salon en ignorant ceux qui n'existent plus ; `false` si
/// Discord a refusé (droits retirés…).
async fn delete_channel(ctx: &Ctx, raw: &str) -> bool {
    let Some(channel_id) = parse_id::<ChannelMarker>(raw) else {
        return true;
    };
    match ctx.http.delete_channel(channel_id).await {
        Ok(_) => true,
        Err(error) if is_not_found(&error) => true,
        Err(error) => {
            tracing::warn!(%channel_id, %error, "suppression d'un salon d'équipe impossible");
            false
        }
    }
}

/// Supprime le vocal et le fil d'une équipe qui disparaît (ou dont le cycle
/// est clos) ; `true` si plus rien ne reste sur Discord.
pub async fn drop_channels(ctx: &Ctx, team: &Team) -> bool {
    let mut done = true;
    for channel in [&team.voice_channel_id, &team.thread_id].into_iter().flatten() {
        done &= delete_channel(ctx, channel).await;
    }
    done
}

/// Tâche périodique : retire les salons des équipes dont le cycle est clos,
/// puis met à jour le panneau des serveurs concernés.
pub async fn sweep_closed(ctx: &Ctx) -> Result<()> {
    let mut touched: Vec<String> = Vec::new();
    for (guild, team) in closed_with_channels(&ctx.db).await? {
        if drop_channels(ctx, &team).await {
            set_channels(&ctx.db, &guild, &team.id, None, None).await?;
            tracing::info!(%guild, team = %team.name, "salons d'une équipe de cycle clos supprimés");
            if !touched.contains(&guild) {
                touched.push(guild);
            }
        }
    }
    for guild in touched {
        super::panel::refresh(ctx, &guild).await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::cycle::service::{self as cycles, NewCycle, Opened, WipeSource};
    use crate::modules::equipes::service::{self as teams, Created, NewTeam, Role};
    use crate::util::time::DbTime;
    use chrono::TimeZone as _;

    fn member(user: &str, role: Role) -> Member {
        Member { user_id: user.into(), role }
    }

    fn allowed(overwrites: &[PermissionOverwrite], id: u64) -> Option<Permissions> {
        overwrites.iter().find(|o| o.id.get() == id).map(|o| o.allow)
    }

    #[test]
    fn the_team_voice_is_closed_to_everyone_but_its_members() {
        let members = [member("11", Role::Titulaire), member("12", Role::Titulaire), member("13", Role::Remplacant)];
        let overwrites = voice_overwrites(Id::new(1), Id::new(99), &members);
        let everyone = overwrites.iter().find(|o| o.id.get() == 1).unwrap();
        assert_eq!(everyone.kind, PermissionOverwriteType::Role);
        assert!(everyone.deny.contains(Permissions::VIEW_CHANNEL | Permissions::CONNECT));
        // Titulaires et remplaçants entrent et parlent ; le bot gère le salon.
        for id in [11, 12, 13] {
            assert!(allowed(&overwrites, id).unwrap().contains(Permissions::CONNECT | Permissions::SPEAK));
        }
        assert!(allowed(&overwrites, 99).unwrap().contains(Permissions::MANAGE_CHANNELS | Permissions::MOVE_MEMBERS));
        assert_eq!(overwrites.len(), 5);
        assert!(overwrites.iter().skip(1).all(|o| o.kind == PermissionOverwriteType::Member));
    }

    #[test]
    fn the_team_voice_ignores_duplicates_and_unreadable_ids() {
        let members =
            [member("11", Role::Titulaire), member("11", Role::Remplacant), member("pas-un-id", Role::Titulaire)];
        assert_eq!(voice_overwrites(Id::new(1), Id::new(99), &members).len(), 3);
        // Le bot membre de son équipe n'a qu'une ligne.
        assert_eq!(voice_overwrites(Id::new(1), Id::new(11), &members).len(), 2);
    }

    #[test]
    fn the_thread_follows_the_members() {
        let members = [member("11", Role::Titulaire), member("12", Role::Remplacant)];
        let current = [Id::new(11), Id::new(13), Id::new(99)];
        let (add, remove) = thread_changes(&current, &members, Id::new(99));
        assert_eq!(add, [Id::new(12)]);
        assert_eq!(remove, [Id::new(13)]);
        assert_eq!(thread_changes(&[Id::new(11), Id::new(12)], &members, Id::new(99)), (vec![], vec![]));
    }

    fn at(day: u32) -> DbTime {
        DbTime(chrono::Utc.with_ymd_and_hms(2026, 12, day, 18, 0, 0).unwrap())
    }

    async fn cycle(db: &SqlitePool, guild: &str, server_id: &str) -> String {
        let new = NewCycle {
            guild,
            server_id,
            server_name: None,
            opened_at: at(1),
            wipe_at: at(8),
            source: WipeSource::Computed,
            by: "lead",
        };
        match cycles::open(db, new, at(1)).await.unwrap() {
            Opened::New(cycle) | Opened::Already(cycle) => cycle.id,
        }
    }

    async fn team(db: &SqlitePool, guild: &str, cycle_id: &str, name: &str) -> String {
        let new = NewTeam { guild, cycle_id, name, color: None, captain: name };
        match teams::create(db, new, at(2)).await.unwrap() {
            Created::Team(team) => team.id,
            other => panic!("équipe non créée : {other:?}"),
        }
    }

    #[tokio::test]
    async fn the_sweep_lists_teams_of_closed_cycles_that_kept_their_channels() {
        let dir = std::env::temp_dir().join(format!("equipes-salons-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        let old = cycle(&db, "g1", "EU-0 1810").await;
        let running = cycle(&db, "g1", "EU-0 2000").await;
        let other = cycle(&db, "g2", "EU-0 1810").await;
        let alpha = team(&db, "g1", &old, "Alpha").await;
        let bravo = team(&db, "g1", &old, "Bravo").await;
        let charlie = team(&db, "g1", &running, "Charlie").await;
        let delta = team(&db, "g2", &other, "Delta").await;
        set_channels(&db, "g1", &alpha, Some("v1"), Some("f1")).await.unwrap();
        set_channels(&db, "g1", &charlie, Some("v3"), None).await.unwrap();
        set_channels(&db, "g2", &delta, None, Some("f4")).await.unwrap();
        // Bornage au serveur : g2 ne touche pas les équipes de g1.
        set_channels(&db, "g2", &bravo, Some("intrus"), None).await.unwrap();
        assert!(closed_with_channels(&db).await.unwrap().is_empty());

        cycles::close(&db, "g1", &old, at(8)).await.unwrap();
        cycles::close(&db, "g2", &other, at(8)).await.unwrap();
        let found = closed_with_channels(&db).await.unwrap();
        let seen: Vec<(&str, &str, Option<&str>, Option<&str>)> = found
            .iter()
            .map(|(g, t)| (g.as_str(), t.name.as_str(), t.voice_channel_id.as_deref(), t.thread_id.as_deref()))
            .collect();
        // Bravo n'a pas de salon, Charlie est d'un cycle en cours.
        assert_eq!(seen, [("g1", "Alpha", Some("v1"), Some("f1")), ("g2", "Delta", None, Some("f4"))]);

        // Une fois les salons retirés, l'équipe reste dans l'archive sans salon.
        set_channels(&db, "g1", &alpha, None, None).await.unwrap();
        assert_eq!(closed_with_channels(&db).await.unwrap().len(), 1);
        assert!(teams::team(&db, "g1", &alpha).await.unwrap().is_some());

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
