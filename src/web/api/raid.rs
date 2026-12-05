//! Alerte raid : tableau (bases du cycle, alertes en cours, historique),
//! base d'une équipe, alerte, « J'arrive », clôture, rôle Défense.
//!
//! Mêmes parcours que `/raid` (`modules::raid::actions`) : message de
//! l'alerte, panneau Discord, appels et direct suivent pareil ; base, alerte et
//! clôture sont journalisées.

use super::{
    ApiError, ApiResult, JsonBody, MemberRef, Members, Session, clan::record, created, districts::DistrictView, iso_db,
    json, require_member,
};
use crate::{
    context::{Context, Ctx},
    modules::{
        audit::{Action, Entry},
        permissions::Perm,
        raid::{
            Outcome, actions, config, may_close,
            service::{self, Alert, Base},
            views,
        },
    },
    util::time::DbTime,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use twilight_model::id::{Id, marker::GuildMarker};
use utoipa::ToSchema;

/// Alertes closes montrées sous les alertes en cours.
const HISTORY_LIMIT: i64 = 30;

/// Message d'erreur du bot pour le site : un horodatage Discord `<t:…:R>` (que
/// le navigateur n'affiche pas) devient « à HH:MM », heure de Paris.
pub(super) fn plain_times(message: &str) -> String {
    let mut out = String::with_capacity(message.len());
    let mut rest = message;
    while let Some(start) = rest.find("<t:") {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        let parsed = tail.find('>').and_then(|end| {
            let seconds = tail[3..end].split(':').next()?.parse::<i64>().ok()?;
            let at = DbTime(jiff::Timestamp::from_second(seconds).ok()?).paris();
            Some((format!("à {}", at.strftime("%H:%M")), end + 1))
        });
        match parsed {
            Some((text, used)) => {
                out.push_str(&text);
                rest = &tail[used..];
            }
            None => {
                out.push_str("<t:");
                rest = &tail[3..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Issue d'une alerte close à la main.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RaidOutcome {
    Repousse,
    Raidee,
    FausseAlerte,
}

impl From<Outcome> for RaidOutcome {
    fn from(outcome: Outcome) -> Self {
        match outcome {
            Outcome::Repousse => Self::Repousse,
            Outcome::Raidee => Self::Raidee,
            Outcome::FausseAlerte => Self::FausseAlerte,
        }
    }
}

impl From<RaidOutcome> for Outcome {
    fn from(outcome: RaidOutcome) -> Self {
        match outcome {
            RaidOutcome::Repousse => Self::Repousse,
            RaidOutcome::Raidee => Self::Raidee,
            RaidOutcome::FausseAlerte => Self::FausseAlerte,
        }
    }
}

/// Base d'une équipe d'un cycle en cours.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RaidBaseView {
    pub id: String,
    pub team_id: String,
    pub team_name: String,
    /// District nommé ; `null` pour une base déclarée avant les districts nommés (voir `label`).
    #[schema(required = true)]
    pub district: Option<DistrictView>,
    pub colony: i64,
    /// « Fall Rock T2 · colonie 12 » (« District 3 · colonie 12 » pour une ancienne base).
    pub label: String,
    pub updated_by: MemberRef,
    pub updated_at: String,
}

/// Une alerte, ouverte ou close.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RaidAlertView {
    pub id: String,
    /// Base visée ; `null` si l'équipe a disparu depuis.
    #[schema(required = true)]
    pub base_id: Option<String>,
    pub team_name: String,
    pub base_label: String,
    pub raised_by: MemberRef,
    pub raised_at: String,
    /// Défenseurs en jeu prévenus en premier.
    pub warned_count: i64,
    /// Appel à tout le rôle Défense.
    #[schema(required = true)]
    pub escalated_at: Option<String>,
    #[schema(required = true)]
    pub voice_channel_id: Option<String>,
    /// Message de l'alerte sur Discord.
    #[schema(required = true)]
    pub message_url: Option<String>,
    /// « J'arrive », dans l'ordre des réponses.
    pub responders: Vec<MemberRef>,
    /// La personne connectée a répondu « J'arrive ».
    pub mine: bool,
    /// La personne connectée peut clore : du clan, et elle l'a lancée, elle arrive, ou `raid.gerer`.
    pub can_close: bool,
    #[schema(required = true)]
    pub closed_at: Option<String>,
    /// Absent avec `closedAt` : close d'office.
    #[schema(required = true)]
    pub closed_by: Option<MemberRef>,
    #[schema(required = true)]
    pub outcome: Option<RaidOutcome>,
    #[schema(required = true)]
    pub attacker: Option<String>,
}

/// Équipe dont la personne connectée peut déclarer la base.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RaidTeamChoice {
    pub id: String,
    pub name: String,
}

/// Délais anti-abus du serveur.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RaidLimits {
    pub base_cooldown_minutes: i64,
    pub hourly_limit: i64,
}

/// Tableau de l'alerte raid.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RaidBoard {
    /// Bases des équipes des cycles en cours.
    pub bases: Vec<RaidBaseView>,
    /// Alertes en cours, la plus récente d'abord.
    pub open: Vec<RaidAlertView>,
    /// Dernières alertes closes, la plus récente d'abord.
    pub history: Vec<RaidAlertView>,
    /// Bases de l'équipe de la personne (alerte en un clic).
    pub my_base_ids: Vec<String>,
    /// Équipes dont la personne peut déclarer la base (titulaire ; `raid.gerer` : toutes).
    pub teams: Vec<RaidTeamChoice>,
    /// `raid.gerer` : toute base, toute alerte, sans délai.
    pub can_manage: bool,
    /// Rôle Défense de la personne ; `null` : aucun rôle réglé.
    #[schema(required = true)]
    pub defense: Option<bool>,
    pub limits: RaidLimits,
}

/// Ce qu'il faut pour dessiner l'alerte raid d'un serveur.
struct Viewer<'a> {
    ctx: &'a Ctx,
    members: Members<'a>,
    me: String,
    manager: bool,
    /// Du clan : seul un membre agit en son nom (un admin hors du clan regarde).
    member: bool,
    channel: Option<String>,
}

impl<'a> Viewer<'a> {
    async fn new(ctx: &'a Ctx, session: &Session, guild_id: Id<GuildMarker>) -> ApiResult<Self> {
        Ok(Self {
            ctx,
            members: Members::new(ctx, guild_id),
            me: session.viewer.id.to_string(),
            manager: session.can(guild_id, Perm::RaidGerer),
            member: crate::modules::permissions::in_group(ctx, guild_id, session.viewer.id).await?,
            channel: config::get(&ctx.db, &guild_id.to_string()).await?.channel_id,
        })
    }

    fn base(&self, base: &Base) -> RaidBaseView {
        RaidBaseView {
            id: base.id.clone(),
            team_id: base.team_id.clone(),
            team_name: base.team_name.clone(),
            district: base.spot().district.as_ref().map(DistrictView::from),
            colony: base.colony,
            label: base.spot().label(),
            updated_by: self.members.get(&base.updated_by),
            updated_at: iso_db(base.updated_at),
        }
    }

    async fn alert(&self, alert: &Alert) -> ApiResult<RaidAlertView> {
        let responders = service::responders(&self.ctx.db, &alert.guild_id, &alert.id).await?;
        Ok(RaidAlertView {
            id: alert.id.clone(),
            base_id: alert.base_id.clone(),
            team_name: alert.team_name.clone(),
            base_label: alert.base_label.clone(),
            raised_by: self.members.get(&alert.raised_by),
            raised_at: iso_db(alert.raised_at),
            warned_count: alert.warned_count,
            escalated_at: alert.escalated_at.map(iso_db),
            voice_channel_id: alert.voice_channel_id.clone(),
            message_url: match (&self.channel, &alert.message_id) {
                (Some(channel), Some(message)) => {
                    Some(format!("https://discord.com/channels/{}/{channel}/{message}", alert.guild_id))
                }
                _ => None,
            },
            mine: responders.contains(&self.me),
            can_close: self.member
                && alert.is_open()
                && may_close(&self.me, &alert.raised_by, &responders, self.manager),
            responders: responders.iter().map(|user| self.members.get(user)).collect(),
            closed_at: alert.closed_at.map(iso_db),
            closed_by: alert.closed_by.as_deref().map(|user| self.members.get(user)),
            outcome: alert.outcome().map(RaidOutcome::from),
            attacker: alert.attacker.clone(),
        })
    }
}

async fn board(ctx: &Ctx, session: &Session, guild_id: Id<GuildMarker>) -> ApiResult<RaidBoard> {
    let gid = guild_id.to_string();
    let viewer = Viewer::new(ctx, session, guild_id).await?;
    let settings = config::get(&ctx.db, &gid).await?;
    let mut open = Vec::new();
    for alert in service::open(&ctx.db, &gid).await? {
        open.push(viewer.alert(&alert).await?);
    }
    let mut history = Vec::new();
    for alert in service::history(&ctx.db, &gid, HISTORY_LIMIT).await? {
        history.push(viewer.alert(&alert).await?);
    }
    let teams: Vec<RaidTeamChoice> = if viewer.manager {
        let mut all = Vec::new();
        for cycle in crate::modules::cycle::service::active(&ctx.db, &gid).await? {
            for team in crate::modules::equipes::service::board(&ctx.db, &gid, &cycle.id).await? {
                all.push(RaidTeamChoice { id: team.id, name: team.name });
            }
        }
        all
    } else {
        service::titular_teams(&ctx.db, &gid, &viewer.me)
            .await?
            .into_iter()
            .map(|(id, name)| RaidTeamChoice { id, name })
            .collect()
    };
    Ok(RaidBoard {
        bases: service::bases(&ctx.db, &gid).await?.iter().map(|base| viewer.base(base)).collect(),
        open,
        history,
        my_base_ids: service::my_bases(&ctx.db, &gid, &viewer.me).await?.into_iter().map(|b| b.id).collect(),
        teams,
        can_manage: viewer.manager,
        defense: actions::has_defense(ctx, &gid, &viewer.me, settings.defense_role_id.as_deref()),
        limits: RaidLimits {
            base_cooldown_minutes: settings.base_cooldown_minutes,
            hourly_limit: settings.hourly_limit,
        },
    })
}

/// Bases du cycle, alertes en cours et historique (`raid.alerter`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/raid", tag = "raid", operation_id = "getRaid",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Tableau de l'alerte raid", body = RaidBoard),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn show(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require(&guild, Perm::RaidAlerter)?;
    Ok(json(&board(&ctx, &session, guild_id).await?))
}

async fn one(ctx: &Ctx, session: &Session, guild_id: Id<GuildMarker>, alert: &Alert) -> ApiResult<RaidAlertView> {
    Viewer::new(ctx, session, guild_id).await?.alert(alert).await
}

/// Emplacement d'une base : district nommé et colonie (le numéro de terrain n'est pas visible en jeu).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RaidBaseInput {
    /// Nom du district tel qu'affiché en jeu (« Fall Rock », ou « Fall Rock T2 »), 40 caractères au plus.
    pub district: String,
    /// Niveau, 1 à 3 : obligatoire pour un district nouveau, ignoré s'il est connu (un écart est refusé).
    #[serde(default)]
    pub tier: Option<i64>,
    /// 1 à 51.
    pub colony: i64,
}

/// Déclare ou corrige la base d'une équipe : titulaire de l'équipe, ou `raid.gerer`.
#[utoipa::path(
    put, path = "/api/guilds/{guild}/raid/bases/{team}", tag = "raid", operation_id = "saveRaidBase",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("team" = String, Path, description = "Identifiant de l'équipe"),
    ),
    request_body = RaidBaseInput,
    responses(
        (status = 200, description = "Base enregistrée", body = RaidBaseView),
        (status = 403, description = "Droit insuffisant ou pas titulaire de l'équipe", body = super::ErrorBody),
        (status = 422, description = "Emplacement invalide, équipe inconnue ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn save_base(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, team)): Path<(String, String)>,
    JsonBody(body): JsonBody<RaidBaseInput>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::RaidAlerter)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let manager = session.can(guild_id, Perm::RaidGerer);
    let me = session.viewer.id.to_string();
    let spot = actions::SpotForm { district: &body.district, tier: body.tier, colony: Some(body.colony) };
    let base = actions::save_base(&ctx, &guild_id.to_string(), team.trim(), &spot, &me, manager).await?.map_err(
        |message| {
            if message == actions::NOT_TITULAR {
                ApiError::new(StatusCode::FORBIDDEN, message)
            } else {
                ApiError::invalid(message)
            }
        },
    )?;
    record(
        &ctx,
        &session,
        guild_id,
        Entry::new(Action::RaidBase, None, views::journal_base(&base.team_name, &base.spot())),
    )
    .await;
    let viewer = Viewer::new(&ctx, &session, guild_id).await?;
    Ok(json(&viewer.base(&base)))
}

/// Alerte à lancer.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RaidAlertCreate {
    pub base_id: String,
}

/// Lance une alerte : défenseurs en jeu prévenus, puis tout le rôle Défense au bout d'une minute.
#[utoipa::path(
    post, path = "/api/guilds/{guild}/raid/alertes", tag = "raid", operation_id = "raiseRaidAlert",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = RaidAlertCreate,
    responses(
        (status = 201, description = "Alerte lancée", body = RaidAlertView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Base inconnue sur un cycle en cours", body = super::ErrorBody),
        (status = 409, description = "Alerte déjà en cours ou délai anti-abus", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn raise(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(body): JsonBody<RaidAlertCreate>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::RaidAlerter)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let manager = session.can(guild_id, Perm::RaidGerer);
    let me = session.viewer.id.to_string();
    let alert =
        actions::raise(&ctx, &guild_id.to_string(), body.base_id.trim(), &me, manager).await?.map_err(|message| {
            if message == actions::NO_BASE {
                ApiError::not_found(message)
            } else {
                ApiError::new(StatusCode::CONFLICT, plain_times(&message))
            }
        })?;
    record(&ctx, &session, guild_id, Entry::new(Action::RaidAlert, None, views::journal_raised(&alert))).await;
    Ok(created(&one(&ctx, &session, guild_id, &alert).await?))
}

async fn find_alert(ctx: &Ctx, guild_id: Id<GuildMarker>, id: &str) -> ApiResult<Alert> {
    service::get(&ctx.db, &guild_id.to_string(), id.trim()).await?.ok_or_else(|| ApiError::not_found(actions::NO_ALERT))
}

/// « J'arrive » sur une alerte en cours.
#[utoipa::path(
    put, path = "/api/guilds/{guild}/raid/alertes/{alert}/arrive", tag = "raid", operation_id = "respondRaidAlert",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("alert" = String, Path, description = "Identifiant de l'alerte"),
    ),
    responses(
        (status = 200, description = "Alerte à jour", body = RaidAlertView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Alerte introuvable", body = super::ErrorBody),
        (status = 409, description = "Alerte close", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn respond(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, alert)): Path<(String, String)>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::RaidAlerter)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let alert = find_alert(&ctx, guild_id, &alert).await?;
    let me = session.viewer.id.to_string();
    let alert = actions::respond(&ctx, &guild_id.to_string(), &alert.id, &me)
        .await?
        .map_err(|message| ApiError::new(StatusCode::CONFLICT, message))?;
    Ok(json(&one(&ctx, &session, guild_id, &alert).await?))
}

/// Clôture d'une alerte.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RaidAlertClose {
    pub outcome: RaidOutcome,
    /// Clan attaquant, 60 caractères au plus.
    pub attacker: Option<String>,
}

/// Clôt une alerte : qui l'a lancée, un défenseur, ou `raid.gerer`.
#[utoipa::path(
    post, path = "/api/guilds/{guild}/raid/alertes/{alert}/cloture", tag = "raid", operation_id = "closeRaidAlert",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("alert" = String, Path, description = "Identifiant de l'alerte"),
    ),
    request_body = RaidAlertClose,
    responses(
        (status = 200, description = "Alerte close", body = RaidAlertView),
        (status = 403, description = "Droit insuffisant : ni lanceur, ni défenseur, ni `raid.gerer`", body = super::ErrorBody),
        (status = 404, description = "Alerte introuvable", body = super::ErrorBody),
        (status = 409, description = "Alerte déjà close", body = super::ErrorBody),
        (status = 422, description = "Clan attaquant trop long, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn close(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, alert)): Path<(String, String)>,
    JsonBody(body): JsonBody<RaidAlertClose>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::RaidAlerter)?;
    require_member(&ctx, guild_id, session.viewer.id).await?;
    let alert = find_alert(&ctx, guild_id, &alert).await?;
    let manager = session.can(guild_id, Perm::RaidGerer);
    let me = session.viewer.id.to_string();
    let closing = (body.outcome.into(), body.attacker.as_deref());
    let alert =
        actions::close(&ctx, &guild_id.to_string(), &alert.id, closing, &me, manager).await?.map_err(|message| {
            match message.as_str() {
                actions::NOT_CLOSER => ApiError::new(StatusCode::FORBIDDEN, message),
                actions::ATTACKER_TOO_LONG => ApiError::invalid(message),
                actions::NO_ALERT => ApiError::not_found(message),
                _ => ApiError::new(StatusCode::CONFLICT, message),
            }
        })?;
    record(&ctx, &session, guild_id, Entry::new(Action::RaidClose, None, views::journal_closed(&alert))).await;
    Ok(json(&one(&ctx, &session, guild_id, &alert).await?))
}

/// Rôle Défense voulu.
#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RaidDefense {
    pub active: bool,
}

/// Active (`raid.alerter`, membre du clan) ou coupe (tout membre du serveur) le rôle Défense de la personne connectée.
#[utoipa::path(
    put, path = "/api/guilds/{guild}/raid/defense", tag = "raid", operation_id = "setRaidDefense",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = RaidDefense,
    responses(
        (status = 200, description = "Rôle à jour", body = RaidDefense),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 409, description = "Aucun rôle Défense réglé, ou Discord refuse", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn set_defense(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(body): JsonBody<RaidDefense>,
) -> ApiResult {
    // Retirer son rôle reste permis hors du clan : un ancien membre ne doit plus recevoir les alertes.
    let guild_id = if body.active {
        let guild_id = session.require(&guild, Perm::RaidAlerter)?;
        require_member(&ctx, guild_id, session.viewer.id).await?;
        guild_id
    } else {
        session.member_of(&guild)?
    };
    let me = session.viewer.id.to_string();
    let active = actions::set_defense(&ctx, &guild_id.to_string(), &me, Some(body.active))
        .await?
        .map_err(|message| ApiError::new(StatusCode::CONFLICT, message))?;
    Ok(json(&RaidDefense { active }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outcomes_keep_their_meaning_between_the_api_and_the_bot() {
        for outcome in Outcome::ALL {
            assert_eq!(Outcome::from(RaidOutcome::from(outcome)), outcome);
        }
        assert_eq!(serde_json::to_value(RaidOutcome::FausseAlerte).unwrap(), "fausse_alerte");
    }

    #[test]
    fn discord_timestamps_read_as_paris_times_on_the_site() {
        // 2026-12-05 20:07 UTC = 21:07 à Paris.
        let at = "2026-12-05T20:07:00Z".parse::<jiff::Timestamp>().unwrap().as_second();
        assert_eq!(
            plain_times(&format!("Nouvelle alerte possible <t:{at}:R>, ou demande à un Lieutenant.")),
            "Nouvelle alerte possible à 21:07, ou demande à un Lieutenant."
        );
        assert_eq!(plain_times("Rien à changer <t:abc:R>"), "Rien à changer <t:abc:R>");
    }
}
