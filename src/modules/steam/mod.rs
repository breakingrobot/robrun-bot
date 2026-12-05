//! Liaison Steam et présence en jeu.
//!
//! Chaque membre lie son compte Steam (connexion Steam sur le site, ou saisie
//! par le staff). Le bot interroge ensuite Steam chaque minute : il sait qui
//! joue à ROB RUN, tient le panneau « Qui est en jeu » et enregistre les
//! sessions de jeu, d'où vient le temps de jeu par cycle.
//! Une fois par jour, le temps de jeu total du compte est relevé à part
//! (`playtime`) : il s'affiche à côté, sans remplacer le temps mesuré.
//!
//! Steam ne dit rien d'un profil privé : le membre apparaît alors « profil
//! privé » et reçoit la marche à suivre.

pub mod api;
pub mod commands;
pub mod decide;
pub mod dm;
pub mod interactions;
pub mod link_panel;
pub mod panel;
pub mod playtime;
pub mod poll;
pub mod service;
pub mod stats;
pub mod store;
pub mod welcome;

pub use poll::spawn;

use crate::context::Ctx;
use std::collections::HashMap;
use twilight_model::guild::Permissions;
use twilight_model::id::{Id, marker::GuildMarker};

/// Adresse de la connexion Steam du site pour ce serveur ; `None` si la
/// connexion au site n'est pas configurée.
pub fn link_url(ctx: &Ctx, guild_id: Id<GuildMarker>) -> Option<String> {
    if !crate::web::auth::enabled(ctx) {
        return None;
    }
    crate::web::auth::public_url(ctx).map(|base| format!("{base}/auth/steam?serveur={guild_id}"))
}

/// Après un changement de liaison (lier, délier, masquer) : site en direct et
/// panneau « Qui est en jeu ». Les erreurs sont tracées, jamais remontées.
pub async fn changed(ctx: &Ctx, guild: &str) {
    ctx.events.publish(guild, crate::events::Topic::Steam);
    if let Err(error) = panel::refresh(ctx, guild, false).await {
        tracing::warn!(?error, %guild, "panneau « Qui est en jeu » impossible à mettre à jour");
    }
}

/// Salon vocal de chaque membre du serveur en vocal (identifiants en texte),
/// d'après le cache des états vocaux.
pub fn in_voice(ctx: &Ctx, guild_id: Id<GuildMarker>) -> HashMap<String, String> {
    let Some(users) = ctx.cache.guild_voice_states(guild_id) else {
        return HashMap::new();
    };
    users
        .iter()
        .filter_map(|user| {
            let state = ctx.cache.voice_state(*user, guild_id)?;
            Some((user.to_string(), state.channel_id().to_string()))
        })
        .collect()
}

/// Un membre du clan sans autre rôle voit-il ce salon ? Permissions de
/// @everyone et du rôle membre sur le serveur, puis dérogations du salon pour
/// @everyone puis pour le rôle membre (ordre de Discord).
pub fn clan_sees(
    base: Permissions,
    everyone: Option<(Permissions, Permissions)>,
    member: Option<(Permissions, Permissions)>,
) -> bool {
    if base.contains(Permissions::ADMINISTRATOR) {
        return true;
    }
    let mut allowed = base;
    for (allow, deny) in [everyone, member].into_iter().flatten() {
        allowed = (allowed - deny) | allow;
    }
    allowed.contains(Permissions::VIEW_CHANNEL)
}

/// Le salon vocal est-il visible du rôle membre du clan (`member_role`) ? Un
/// salon inconnu du cache est tenu pour privé.
pub fn voice_is_public(ctx: &Ctx, guild_id: Id<GuildMarker>, channel_id: &str, member_role: Option<&str>) -> bool {
    use twilight_model::{channel::permission_overwrite::PermissionOverwriteType, guild::Permissions as P};
    let Some(channel) =
        channel_id.parse().ok().and_then(|id: Id<twilight_model::id::marker::ChannelMarker>| ctx.cache.channel(id))
    else {
        return false;
    };
    let role_perms = |id: Option<Id<twilight_model::id::marker::RoleMarker>>| {
        id.and_then(|id| ctx.cache.role(id)).map_or(P::empty(), |role| role.permissions)
    };
    let everyone_id = guild_id.cast();
    let member_id = member_role.and_then(|id| id.parse().ok());
    let base = role_perms(Some(everyone_id)) | role_perms(member_id);
    let overwrite = |target: Option<Id<twilight_model::id::marker::RoleMarker>>| {
        let target = target?;
        channel.permission_overwrites.as_ref()?.iter().find_map(|o| {
            (o.kind == PermissionOverwriteType::Role && o.id == target.cast()).then_some((o.allow, o.deny))
        })
    };
    clan_sees(base, overwrite(Some(everyone_id)), overwrite(member_id))
}

/// Identifiant Steam de ROB RUN.
pub const APP_ID: &str = "4262460";

/// Ce que Steam montre d'un membre lié.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// Joue à ROB RUN.
    InGame,
    /// Joue à autre chose.
    Other(String),
    /// Connecté à Steam, sans jeu en cours.
    Online,
    Offline,
    /// Profil privé : Steam ne dit rien.
    Private,
}

impl State {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InGame => "ingame",
            Self::Other(_) => "other",
            Self::Online => "online",
            Self::Offline => "offline",
            Self::Private => "private",
        }
    }

    /// Relit un état stocké ; une valeur inconnue vaut « hors ligne ».
    pub fn from_stored(code: &str, game_name: Option<String>) -> Self {
        match code {
            "ingame" => Self::InGame,
            "other" => Self::Other(game_name.unwrap_or_default()),
            "online" => Self::Online,
            "private" => Self::Private,
            _ => Self::Offline,
        }
    }

    pub fn game_name(&self) -> Option<&str> {
        match self {
            Self::Other(name) if !name.is_empty() => Some(name),
            _ => None,
        }
    }
}

/// Ce qu'un membre a saisi pour désigner un compte Steam.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProfileRef {
    /// SteamID64, lu tel quel ou dans une adresse `/profiles/…`.
    Id(String),
    /// Nom personnalisé (`/id/…`), à résoudre auprès de Steam.
    Vanity(String),
}

/// Premier SteamID64 des comptes individuels.
const STEAM_ID_BASE: u64 = 76_561_197_960_265_728;

/// SteamID64 d'un compte individuel : 17 chiffres au-dessus de la base.
pub fn is_steam_id(raw: &str) -> bool {
    raw.len() == 17 && raw.bytes().all(|b| b.is_ascii_digit()) && raw.parse::<u64>().is_ok_and(|id| id > STEAM_ID_BASE)
}

/// Lit une adresse de profil, un SteamID64, un code ami ou un nom personnalisé.
pub fn parse_profile(raw: &str) -> Option<ProfileRef> {
    let raw = raw.trim().trim_end_matches('/');
    if raw.is_empty() {
        return None;
    }
    if is_steam_id(raw) {
        return Some(ProfileRef::Id(raw.to_owned()));
    }
    // Code ami : l'identifiant de compte, à ajouter à la base.
    if (1..=10).contains(&raw.len())
        && raw.bytes().all(|b| b.is_ascii_digit())
        && let Ok(account) = raw.parse::<u64>()
    {
        return Some(ProfileRef::Id((STEAM_ID_BASE + account).to_string()));
    }
    let path = raw
        .strip_prefix("https://")
        .or_else(|| raw.strip_prefix("http://"))
        .unwrap_or(raw)
        .strip_prefix("steamcommunity.com/");
    match path {
        Some(path) => {
            let mut parts = path.split('/');
            match (parts.next(), parts.next()) {
                (Some("profiles"), Some(id)) if is_steam_id(id) => Some(ProfileRef::Id(id.to_owned())),
                (Some("id"), Some(name)) if is_vanity(name) => Some(ProfileRef::Vanity(name.to_owned())),
                _ => None,
            }
        }
        None => is_vanity(raw).then(|| ProfileRef::Vanity(raw.to_owned())),
    }
}

/// Nom personnalisé Steam : lettres, chiffres, `_` et `-`, 2 à 32 caractères.
fn is_vanity(raw: &str) -> bool {
    (2..=32).contains(&raw.len()) && raw.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Adresse du profil d'un compte.
pub fn profile_url(steam_id: &str) -> String {
    format!("https://steamcommunity.com/profiles/{steam_id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_way_to_name_a_profile() {
        let id = "76561198000000001";
        let found = |raw: &str| parse_profile(raw);
        assert_eq!(found(id), Some(ProfileRef::Id(id.into())));
        assert_eq!(found(&format!("https://steamcommunity.com/profiles/{id}/")), Some(ProfileRef::Id(id.into())));
        assert_eq!(found(&format!("steamcommunity.com/profiles/{id}/games")), Some(ProfileRef::Id(id.into())));
        assert_eq!(found("https://steamcommunity.com/id/ton-pseudo/"), Some(ProfileRef::Vanity("ton-pseudo".into())));
        assert_eq!(found("  ton_pseudo "), Some(ProfileRef::Vanity("ton_pseudo".into())));
        // Code ami : identifiant de compte.
        assert_eq!(found("39734273"), Some(ProfileRef::Id("76561198000000001".into())));
    }

    #[test]
    fn refuses_what_is_not_a_profile() {
        for raw in ["", "https://example.com/id/x", "steamcommunity.com/groups/clan", "un pseudo", "é", "x"] {
            assert_eq!(parse_profile(raw), None, "{raw}");
        }
        // 17 chiffres hors de la plage des comptes individuels.
        assert!(!is_steam_id("12345678901234567"));
        assert!(!is_steam_id("7656119800000000a"));
    }

    #[test]
    fn states_round_trip_through_storage() {
        for state in [State::InGame, State::Other("Rust".into()), State::Online, State::Offline, State::Private] {
            let name = state.game_name().map(str::to_owned);
            assert_eq!(State::from_stored(state.code(), name), state);
        }
        assert_eq!(State::from_stored("inconnu", None), State::Offline);
    }
}

#[cfg(test)]
mod voice_tests {
    use super::*;

    const VIEW: Permissions = Permissions::VIEW_CHANNEL;

    #[test]
    fn a_team_voice_is_hidden_from_the_clan_but_a_common_one_is_not() {
        // Salon commun : aucune dérogation.
        assert!(clan_sees(VIEW, None, None));
        // Vocal d'équipe : @everyone refusé, seuls les membres de l'équipe autorisés un par un.
        assert!(!clan_sees(VIEW, Some((Permissions::empty(), VIEW)), None));
        // Salon du clan : @everyone refusé, rôle membre autorisé.
        assert!(clan_sees(VIEW, Some((Permissions::empty(), VIEW)), Some((VIEW, Permissions::empty()))));
        // Le rôle membre refusé l'emporte sur @everyone autorisé.
        assert!(!clan_sees(VIEW, Some((VIEW, Permissions::empty())), Some((Permissions::empty(), VIEW))));
        assert!(clan_sees(Permissions::ADMINISTRATOR, Some((Permissions::empty(), VIEW)), None));
    }
}
