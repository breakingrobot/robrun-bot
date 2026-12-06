//! Vocaux à la demande : rejoindre le salon d'entrée ouvre un vocal dans la
//! catégorie réglée, où le membre est déplacé ; le vocal est supprimé quand il
//! se vide. Il faut un compte Steam lié et le droit `vocal.creer`.
//!
//! Une tâche périodique rattrape ce que les événements ont manqué (vocaux
//! vides restés après un redémarrage) et retire les salons des équipes dont le
//! cycle est clos.

pub mod decide;
pub mod service;

use crate::{
    context::{Context, Ctx},
    discord::{
        interaction::{GUILD_ONLY, Ix, MANAGE_GUILD_ONLY, Reply},
        members,
        messages::{self, Outgoing, is_not_found, parse_id},
        options::Options,
    },
    events::Topic,
    modules::{
        equipes,
        permissions::{Grants, Holder, Perm},
        steam::service as steam,
    },
    util::time::DbTime,
};
use anyhow::Result;
use decide::{Access, Action, Room, Situation, decide, joined_hub};
use std::time::Duration;
use twilight_model::{
    channel::ChannelType,
    guild::Permissions,
    id::{
        Id,
        marker::{ChannelMarker, GuildMarker, UserMarker},
    },
    voice::VoiceState,
};
use twilight_util::builder::command::{BooleanBuilder, ChannelBuilder, SubCommandBuilder};

/// Intervalle de la tâche de nettoyage.
const SWEEP_EVERY: Duration = Duration::from_secs(5 * 60);

/// Personnes dans un salon vocal, d'après le cache ; `None` si le salon n'existe plus.
fn occupants(ctx: &Ctx, channel: &str) -> Option<usize> {
    let channel_id = parse_id::<ChannelMarker>(channel)?;
    ctx.cache.channel(channel_id)?;
    Some(ctx.cache.voice_channel_states(channel_id).map_or(0, Iterator::count))
}

/// Changement d'état vocal d'un membre (événement gateway, cache déjà à jour).
pub async fn on_voice_state(ctx: &Ctx, state: &VoiceState) {
    let Some(guild_id) = state.guild_id else {
        return;
    };
    if let Err(error) = handle(ctx, guild_id, state).await {
        tracing::warn!(%guild_id, user_id = %state.user_id, ?error, "vocaux à la demande : erreur");
    }
}

async fn handle(ctx: &Ctx, guild_id: Id<GuildMarker>, state: &VoiceState) -> Result<()> {
    let guild = guild_id.to_string();
    let config = service::config(&ctx.db, &guild).await?;
    let known = service::rooms(&ctx.db, &guild).await?;
    if config.hub_channel_id.is_none() && known.is_empty() {
        return Ok(());
    }
    // Les salons disparus sont oubliés par la tâche de nettoyage.
    let rooms: Vec<Room> = known
        .into_iter()
        .filter_map(|(channel_id, created_at)| {
            let occupants = occupants(ctx, &channel_id)?;
            Some(Room { channel_id, occupants, created_at })
        })
        .collect();
    let current = state.channel_id.map(|id| id.to_string());
    let hub = config.hub_channel_id.as_deref();
    let access =
        if joined_hub(current.as_deref(), hub) { access(ctx, guild_id, state).await? } else { Access::Allowed };
    let situation = Situation {
        current: current.as_deref(),
        hub,
        category_set: config.category_id.is_some(),
        access,
        rooms: &rooms,
        now: DbTime::now(),
    };
    for action in decide(&situation) {
        match action {
            Action::Create => {
                // Un vocal par personne : qui en a déjà un y retourne. Sans cela, entrer et sortir
                // du salon d'entrée en boucle remplirait la catégorie pour tout le monde.
                let mine = service::rooms_of(&ctx.db, &guild, &state.user_id.to_string()).await?;
                let existing = mine.iter().find(|channel| occupants(ctx, channel).is_some()).and_then(|c| parse_id(c));
                if let Some(channel) = existing {
                    move_to(ctx, guild_id, state.user_id, channel).await;
                } else if let Some(category) = config.category_id.as_deref().and_then(parse_id) {
                    open_room(ctx, guild_id, category, state.user_id).await?;
                }
            }
            Action::Refuse(reason) => refuse(ctx, guild_id, state.user_id, reason).await,
            Action::Delete(channel) => close_room(ctx, &guild, &channel).await?,
        }
    }
    Ok(())
}

/// Droit d'ouvrir un vocal : `vocal.creer` (rôles du cache) et compte Steam lié.
async fn access(ctx: &Ctx, guild_id: Id<GuildMarker>, state: &VoiceState) -> Result<Access> {
    let roles = match &state.member {
        Some(member) => member.roles.clone(),
        None => ctx.cache.member(guild_id, state.user_id).map(|m| m.roles().to_vec()).unwrap_or_default(),
    };
    let permissions = members::guild_permissions(ctx, guild_id, state.user_id, &roles);
    let holder = Holder {
        roles: roles.iter().map(ToString::to_string).collect(),
        manage_guild: permissions.contains(Permissions::MANAGE_GUILD),
        manage_messages: permissions.contains(Permissions::MANAGE_MESSAGES),
    };
    if !Grants::load(&ctx.db, guild_id, holder).await?.can(Perm::VocalCreer) {
        return Ok(Access::NotAllowed);
    }
    if steam::link_of(&ctx.db, &guild_id.to_string(), &state.user_id.to_string()).await?.is_none() {
        return Ok(Access::NoSteam);
    }
    Ok(Access::Allowed)
}

/// Crée un vocal temporaire dans la catégorie et l'enregistre : il est
/// supprimé quand il se vide, comme tout vocal à la demande.
async fn create_room(
    ctx: &Ctx,
    guild_id: Id<GuildMarker>,
    category: Id<ChannelMarker>,
    name: &str,
    owner: Id<UserMarker>,
) -> Result<Id<ChannelMarker>> {
    let name = crate::util::format::truncate(name, 100);
    let channel = ctx
        .http
        .create_guild_channel(guild_id, &name)
        .kind(ChannelType::GuildVoice)
        .parent_id(category)
        .await?
        .model()
        .await?;
    let guild = guild_id.to_string();
    service::add_room(&ctx.db, &guild, &channel.id.to_string(), &owner.to_string(), DbTime::now()).await?;
    ctx.events.publish(&guild, Topic::Vocaux);
    Ok(channel.id)
}

/// Déplace dans un vocal un membre déjà connecté en vocal ; sans bruit sinon.
pub async fn move_to(ctx: &Ctx, guild_id: Id<GuildMarker>, user_id: Id<UserMarker>, channel: Id<ChannelMarker>) {
    if let Err(error) = ctx.http.update_guild_member(guild_id, user_id).channel_id(Some(channel)).await {
        tracing::debug!(%guild_id, %user_id, %error, "déplacement vers un vocal temporaire impossible");
    }
}

/// Ouvre un vocal temporaire pour un autre module (groupe de mates…), dans la
/// catégorie des vocaux à la demande. `None` sans catégorie réglée.
pub async fn open_temporary(
    ctx: &Ctx,
    guild_id: Id<GuildMarker>,
    name: &str,
    owner: Id<UserMarker>,
) -> Result<Option<Id<ChannelMarker>>> {
    let config = service::config(&ctx.db, &guild_id.to_string()).await?;
    let Some(category) = config.category_id.as_deref().and_then(parse_id) else { return Ok(None) };
    Ok(Some(create_room(ctx, guild_id, category, name, owner).await?))
}

/// Crée un vocal dans la catégorie, l'enregistre et y déplace le membre.
async fn open_room(
    ctx: &Ctx,
    guild_id: Id<GuildMarker>,
    category: Id<ChannelMarker>,
    user_id: Id<UserMarker>,
) -> Result<()> {
    let owner = members::display_name(ctx, guild_id, user_id).unwrap_or_else(|| "membre".to_owned());
    let channel = create_room(ctx, guild_id, category, &format!("🔊 Vocal de {owner}"), user_id).await?;
    // Parti entre-temps : le vocal vide sera supprimé après le délai de grâce.
    move_to(ctx, guild_id, user_id, channel).await;
    Ok(())
}

/// Explique le refus en message privé et sort le membre du salon d'entrée.
async fn refuse(ctx: &Ctx, guild_id: Id<GuildMarker>, user_id: Id<UserMarker>, reason: Access) {
    let text = match reason {
        Access::NoSteam => {
            "🔊 Pour ouvrir un vocal à la demande, il te faut un compte Steam lié. Lie-le avec le bouton « Lier mon \
             compte » du panneau Steam du serveur, puis rejoins à nouveau le salon d'entrée."
        }
        _ => "🔊 Tu n'as pas le droit d'ouvrir un vocal à la demande sur ce serveur : demande à un lead.",
    };
    if let Err(error) = ctx.http.update_guild_member(guild_id, user_id).channel_id(None).await {
        tracing::debug!(%guild_id, %user_id, %error, "sortie du salon d'entrée impossible");
    }
    let sent = async {
        let channel = ctx.http.create_private_channel(user_id).await?.model().await?;
        messages::send(ctx, channel.id, &Outgoing::text(text)).await
    };
    if let Err(error) = sent.await {
        tracing::debug!(%user_id, ?error, "message privé du refus de vocal impossible");
    }
}

/// Supprime un vocal vide et l'oublie (aussi s'il n'existait déjà plus).
async fn close_room(ctx: &Ctx, guild: &str, channel: &str) -> Result<()> {
    if let Some(channel_id) = parse_id::<ChannelMarker>(channel) {
        match ctx.http.delete_channel(channel_id).await {
            Ok(_) => {}
            Err(error) if is_not_found(&error) => {}
            Err(error) => {
                tracing::warn!(%channel_id, %error, "suppression d'un vocal à la demande impossible");
                return Ok(());
            }
        }
    }
    service::remove_room(&ctx.db, guild, channel).await?;
    ctx.events.publish(guild, Topic::Vocaux);
    Ok(())
}

/// Nettoie les vocaux d'un serveur présent dans le cache (arrivée du serveur
/// au démarrage, ou tâche périodique).
pub async fn sweep_guild(ctx: &Ctx, guild_id: Id<GuildMarker>) {
    // Sans le serveur en cache, tout vocal paraîtrait disparu.
    if ctx.cache.guild(guild_id).is_none() {
        return;
    }
    let guild = guild_id.to_string();
    let result = async {
        let swept = service::sweep(&ctx.db, &guild, |channel| occupants(ctx, channel), DbTime::now()).await?;
        if !swept.forgotten.is_empty() {
            ctx.events.publish(&guild, Topic::Vocaux);
        }
        for channel in swept.delete {
            close_room(ctx, &guild, &channel).await?;
        }
        anyhow::Ok(())
    };
    if let Err(error) = result.await {
        tracing::warn!(%guild_id, ?error, "nettoyage des vocaux impossible");
    }
}

/// Lance la tâche périodique : vocaux vides, salons des équipes de cycles clos.
pub fn spawn_sweeper(ctx: Context) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(SWEEP_EVERY);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            match service::guilds_with_rooms(&ctx.db).await {
                Ok(guilds) => {
                    for guild_id in guilds.iter().filter_map(|guild| parse_id(guild)) {
                        sweep_guild(&ctx, guild_id).await;
                    }
                }
                Err(error) => tracing::warn!(?error, "vocaux : lecture des serveurs impossible"),
            }
            if let Err(error) = equipes::salons::sweep_closed(&ctx).await {
                tracing::warn!(?error, "salons des équipes de cycles clos : nettoyage impossible");
            }
        }
    });
}

/// `/config vocal`.
pub fn config_subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new("vocal", "Vocaux à la demande : salon d'entrée et catégorie")
        .option(
            ChannelBuilder::new("entree", "Salon vocal d'entrée : le rejoindre ouvre un vocal")
                .channel_types([ChannelType::GuildVoice]),
        )
        .option(
            ChannelBuilder::new("categorie", "Catégorie où les vocaux sont créés")
                .channel_types([ChannelType::GuildCategory]),
        )
        .option(BooleanBuilder::new("desactiver", "Ne plus ouvrir de vocal à la demande"))
}

pub async fn config(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    let guild = guild_id.to_string();
    let mut settings = service::config(&ix.ctx.db, &guild).await?;
    let hub = options.channel("entree").map(|id| id.to_string());
    let category = options.channel("categorie").map(|id| id.to_string());
    let off = options.boolean("desactiver") == Some(true);
    let changing = hub.is_some() || category.is_some() || off;
    if changing {
        if !ix.has_permission(Permissions::MANAGE_GUILD) {
            return ix.reply(Reply::ephemeral(MANAGE_GUILD_ONLY)).await;
        }
        if off {
            settings.hub_channel_id = None;
        } else if hub.is_some() {
            settings.hub_channel_id = hub;
        }
        if category.is_some() {
            settings.category_id = category;
        }
        service::set_config(&ix.ctx.db, &guild, &settings).await?;
    }
    let shown =
        |id: &Option<String>, unset: &str| id.as_ref().map_or_else(|| unset.to_owned(), |id| format!("<#{id}>"));
    let mut text = format!(
        "**Vocaux à la demande**\nSalon d'entrée : {}\nCatégorie : {}",
        shown(&settings.hub_channel_id, "aucun (`/config vocal entree:…`)"),
        shown(&settings.category_id, "aucune (`/config vocal categorie:…`)"),
    );
    if settings.hub_channel_id.is_some() && settings.category_id.is_none() {
        text.push_str("\nIl manque la catégorie : aucun vocal ne peut être ouvert.");
    }
    if changing {
        text.push_str("\nRéglages enregistrés.");
    }
    ix.reply(Reply::ephemeral(text)).await
}
