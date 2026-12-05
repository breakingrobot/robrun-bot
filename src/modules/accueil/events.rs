//! Arrivées et départs du serveur : message de bienvenue et message de départ.
//!
//! Tout le monde est concerné, clan ou non : aucune garde membre, et rien n'est
//! enregistré au nom de la personne. Seule la mention de l'arrivant pingue ;
//! une vague d'arrivées ou de départs est freinée ([`burst`](super::burst)) ;
//! les erreurs Discord (salon supprimé, droits retirés) sont tracées.

use super::{
    Newcomer, Place, Settings,
    burst::{Burst, Way},
    service,
};
use crate::{
    context::Ctx,
    discord::{
        members,
        messages::{self, Outgoing, parse_id},
    },
    util::time::DbTime,
};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
};
use twilight_model::{
    gateway::payload::incoming::MemberAdd,
    id::{Id, marker::GuildMarker},
    user::User,
};

/// Compteurs du frein, par serveur et par sens.
type Bursts = HashMap<(Id<GuildMarker>, Way), Burst>;

/// En mémoire : un redémarrage remet les compteurs à zéro.
static BURSTS: LazyLock<Mutex<Bursts>> = LazyLock::new(Default::default);

/// Le frein laisse-t-il partir ce message ? Sinon, la retenue est tracée.
fn admit(guild_id: Id<GuildMarker>, way: Way) -> bool {
    let Ok(mut bursts) = BURSTS.lock() else { return true };
    let burst = bursts.entry((guild_id, way)).or_default();
    if burst.admit(DbTime::now().unix()) {
        return true;
    }
    let what = match way {
        Way::Arrival => "arrivées",
        Way::Departure => "départs",
    };
    tracing::warn!(
        %guild_id,
        held = burst.held(),
        "accueil : vague de {what}, {} message(s) retenu(s) (plus de {} en {} s)",
        burst.held(),
        super::burst::MAX,
        super::burst::WINDOW_SECS
    );
    false
}

/// Pseudo affiché d'un compte : nom global, sinon nom d'utilisateur.
fn shown_name(user: &User) -> String {
    user.global_name.clone().unwrap_or_else(|| user.name.clone())
}

/// Réglages du serveur ; une erreur de lecture est tracée.
async fn settings(ctx: &Ctx, guild_id: Id<GuildMarker>) -> Option<Settings> {
    match service::get(&ctx.db, &guild_id.to_string()).await {
        Ok(settings) => Some(settings),
        Err(error) => {
            tracing::error!(%guild_id, ?error, "accueil : réglages illisibles");
            None
        }
    }
}

/// Envoie un message dans un salon réglé, en traçant un refus de Discord.
async fn post(ctx: &Ctx, guild_id: Id<GuildMarker>, channel: &str, message: &Outgoing, what: &str) {
    let Some(channel_id) = parse_id(channel) else { return };
    if let Err(error) = messages::send(ctx, channel_id, message).await {
        tracing::warn!(%guild_id, %channel_id, ?error, "accueil : {what} impossible");
    }
}

/// Événement `MemberAdd` : message de bienvenue si le salon est réglé.
/// `member_count` : membres du serveur lus dès l'arrivée appliquée au cache (arrivant compris).
pub async fn on_member_add(ctx: &Ctx, added: &MemberAdd, member_count: Option<u64>) {
    let newcomer = Newcomer {
        user_id: added.user.id.to_string(),
        bot: added.user.bot,
        name: added.nick.clone().unwrap_or_else(|| shown_name(&added.user)),
        avatar_url: members::avatar_url(&added.user),
    };
    if newcomer.bot {
        return;
    }
    let guild_id = added.guild_id;
    let Some(settings) = settings(ctx, guild_id).await else { return };
    let Some(channel) = settings.channel_id.clone() else { return };
    let place = Place {
        guild_name: ctx.cache.guild(guild_id).map(|g| g.name().to_owned()).unwrap_or_else(|| "le serveur".to_owned()),
        member_count,
        now: DbTime::now(),
    };
    let Some(message) = super::welcome_message(&settings, &newcomer, &place) else { return };
    if admit(guild_id, Way::Arrival) {
        post(ctx, guild_id, &channel, &message, "message de bienvenue").await;
    }
}

/// Événement `MemberRemove` (départ, exclusion ou bannissement) : message de
/// départ, sans mention, s'il est actif. L'effacement des données du partant
/// reste l'affaire de `depart`.
pub async fn on_member_remove(ctx: &Ctx, guild_id: Id<GuildMarker>, user: &User) {
    if ctx.cache.current_user().is_some_and(|me| me.id == user.id) {
        return;
    }
    let Some(message) = super::goodbye_message(&shown_name(user), user.bot) else { return };
    let Some(settings) = settings(ctx, guild_id).await else { return };
    let Some(channel) = super::goodbye_channel(&settings) else { return };
    if admit(guild_id, Way::Departure) {
        post(ctx, guild_id, channel, &message, "message de départ").await;
    }
}
