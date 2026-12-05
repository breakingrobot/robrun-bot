//! Accueil en direct d'un serveur : qui est en jeu, cycles en cours avec leur
//! jour et leur compte à rebours, équipes en jeu et trios complets.

use super::{
    ApiResult, MemberRef, Members, Session,
    clan::{Sight, require_clan},
    cycles::{self, CycleSummary},
    equipes::Lookup,
    iso_db, json,
    membres::{self, SteamAccount},
};
use crate::{
    context::Context,
    modules::{
        cycle::service as cycle_service,
        equipes::service::{self as equipes, Role},
        permissions::Perm,
        steam::State as SteamState,
    },
    util::time::DbTime,
};
use axum::extract::{Path, State};
use serde::Serialize;
use twilight_model::{
    guild::Permissions,
    id::{
        Id,
        marker::{ChannelMarker, UserMarker},
    },
};
use utoipa::ToSchema;

/// Équipe, en bref.
#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeamTag {
    pub id: String,
    pub name: String,
    #[schema(required = true)]
    pub color: Option<u32>,
}

/// Salon vocal où se trouve un membre.
#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VoiceTag {
    pub channel_id: String,
    pub name: String,
}

/// Membre en jeu.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlayerInGame {
    pub member: MemberRef,
    pub steam: SteamAccount,
    /// En jeu depuis (ISO 8601 UTC).
    pub since: String,
    /// Son équipe dans un cycle en cours (titulaire d'abord).
    #[schema(required = true)]
    pub team: Option<TeamTag>,
    /// Salon vocal où il se trouve, s'il est en vocal dans un salon que la
    /// personne connectée voit sur Discord.
    #[schema(required = true)]
    pub voice: Option<VoiceTag>,
}

/// Équipe dont au moins un membre est en jeu.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeamInGame {
    pub team: TeamTag,
    pub cycle_id: String,
    /// Membres de l'équipe en jeu, titulaires d'abord.
    pub players: Vec<MemberRef>,
    /// Les 3 titulaires sont en jeu.
    pub trio_in_game: bool,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HomeResponse {
    /// Heure du serveur (ISO 8601 UTC), pour caler les comptes à rebours.
    pub now: String,
    /// Membres en jeu, par nom (comptes masqués exclus, sauf le sien et pour le staff).
    pub in_game: Vec<PlayerInGame>,
    /// Cycles en cours, le prochain wipe d'abord.
    pub cycles: Vec<CycleSummary>,
    /// Équipes en jeu, trios complets d'abord.
    pub teams: Vec<TeamInGame>,
}

/// Accueil en direct : qui est en jeu, cycles en cours, équipes en jeu (`steam.voir`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/accueil", tag = "accueil", operation_id = "getHome",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Accueil", body = HomeResponse),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn home(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    // Serveur de jeu et équipes : réservés au clan, comme `/cycles` ; qui est en jeu : `steam.voir`.
    let guild_id = require_clan(&session, &guild)?;
    if !session.can(guild_id, Perm::SteamVoir) {
        return Err(session.denied(guild_id, Perm::SteamVoir));
    }
    let gid = guild_id.to_string();
    let now = DbTime::now();
    let sight = Sight::of(&session, guild_id);
    let lookup = Lookup::load(&ctx, &session, guild_id, sight.clone()).await?;
    let members = Members::new(&ctx, guild_id);
    let active = cycle_service::active(&ctx.db, &gid).await?;

    // Équipes des cycles en cours ; l'équipe d'un membre : titulaire d'abord.
    let mut teams = Vec::new();
    for cycle in &active {
        teams.extend(equipes::board(&ctx.db, &gid, &cycle.id).await?);
    }
    let team_of = |user: &str| {
        let place = |role: Role| teams.iter().find(|t| t.members.iter().any(|m| m.user_id == user && m.role == role));
        place(Role::Titulaire).or_else(|| place(Role::Remplacant)).map(|t| TeamTag {
            id: t.id.clone(),
            name: t.name.clone(),
            color: t.color,
        })
    };

    let in_voice = crate::modules::steam::in_voice(&ctx, guild_id);
    let voice_of = |user: &str| voice_tag(&ctx, session.viewer.id, in_voice.get(user)?);

    let mut in_game: Vec<PlayerInGame> = membres::roster(&ctx, &gid)
        .await?
        .into_values()
        .filter(|p| p.state == SteamState::InGame && sight.sees(&p.link))
        .map(|p| PlayerInGame {
            member: members.get(&p.link.user_id),
            steam: SteamAccount::from(&p.link),
            since: iso_db(p.since),
            team: team_of(&p.link.user_id),
            voice: voice_of(&p.link.user_id),
        })
        .collect();
    in_game.sort_by_cached_key(|p| (p.member.name.to_lowercase(), p.member.id.clone()));

    let mut live: Vec<TeamInGame> = teams
        .iter()
        .filter_map(|team| {
            let players: Vec<MemberRef> = team
                .members
                .iter()
                .filter(|m| lookup.in_game(&m.user_id) == Some(true))
                .map(|m| members.get(&m.user_id))
                .collect();
            if players.is_empty() {
                return None;
            }
            // Même règle que le panneau Discord : trois membres de l'équipe, remplaçants compris.
            let trio_in_game = players.len() >= crate::modules::steam::panel::TRIO;
            Some(TeamInGame {
                team: TeamTag { id: team.id.clone(), name: team.name.clone(), color: team.color },
                cycle_id: team.cycle_id.clone(),
                players,
                trio_in_game,
            })
        })
        .collect();
    live.sort_by_key(|t| !t.trio_in_game);

    Ok(json(&HomeResponse {
        now: iso_db(now),
        in_game,
        cycles: active.iter().map(|c| cycles::summary(c, now)).collect(),
        teams: live,
    }))
}

/// Salon vocal tel que `viewer` le voit sur Discord : `None` s'il ne peut pas
/// voir ce salon (son nom ne se devine pas sur le site).
fn voice_tag(ctx: &Context, viewer: Id<UserMarker>, channel: &str) -> Option<VoiceTag> {
    let channel_id: Id<ChannelMarker> = channel.parse().ok()?;
    let allowed = ctx.cache.permissions().in_channel(viewer, channel_id).ok()?;
    if !allowed.contains(Permissions::VIEW_CHANNEL) {
        return None;
    }
    let name = ctx.cache.channel(channel_id)?.name.clone()?;
    Some(VoiceTag { channel_id: channel.to_owned(), name })
}
