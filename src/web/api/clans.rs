//! Clans adverses : liste avec bilans, fiche (notes du staff, historique des
//! affrontements), ajout et modification, statut, notes, affrontements saisis.
//!
//! Mêmes parcours que `/clan` (`modules::clans::actions`) : le site en direct
//! suit pareil et chaque écriture est journalisée. Les notes sont des données
//! sensibles : visibles à partir de Soldat (`clan.voir`), comme sur Discord.

use super::{
    ApiError, ApiResult, JsonBody, MemberRef, Members, Session, clan::record, created, iso_db, json, no_content,
    ops::french_day, require_member,
};
use crate::{
    context::{Context, Ctx},
    modules::{
        audit::{Action, Entry},
        clans::{
            Clash, Outcome, Source, Status, Tally,
            actions::{self, ClashInput, Detail, Summary},
            service::{Clan, ManualClash, Note},
            views,
        },
        permissions::Perm,
    },
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use twilight_model::id::{Id, marker::GuildMarker};
use utoipa::ToSchema;

/// Statut diplomatique d'un clan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ClanStatus {
    Allie,
    Treve,
    Neutre,
    Hostile,
}

impl From<Status> for ClanStatus {
    fn from(status: Status) -> Self {
        match status {
            Status::Allie => Self::Allie,
            Status::Treve => Self::Treve,
            Status::Neutre => Self::Neutre,
            Status::Hostile => Self::Hostile,
        }
    }
}

impl From<ClanStatus> for Status {
    fn from(status: ClanStatus) -> Self {
        match status {
            ClanStatus::Allie => Self::Allie,
            ClanStatus::Treve => Self::Treve,
            ClanStatus::Neutre => Self::Neutre,
            ClanStatus::Hostile => Self::Hostile,
        }
    }
}

/// Issue d'un affrontement, pour nous.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ClanOutcome {
    Victoire,
    Defaite,
    Nul,
}

impl From<Outcome> for ClanOutcome {
    fn from(outcome: Outcome) -> Self {
        match outcome {
            Outcome::Victoire => Self::Victoire,
            Outcome::Defaite => Self::Defaite,
            Outcome::Nul => Self::Nul,
        }
    }
}

impl From<ClanOutcome> for Outcome {
    fn from(outcome: ClanOutcome) -> Self {
        match outcome {
            ClanOutcome::Victoire => Self::Victoire,
            ClanOutcome::Defaite => Self::Defaite,
            ClanOutcome::Nul => Self::Nul,
        }
    }
}

/// D'où vient un affrontement : saisi par le staff, alerte raid ou op close.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ClanClashSource {
    Manuel,
    Alerte,
    Op,
}

/// Bilan : victoires, défaites, nuls.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClanTally {
    pub victories: u32,
    pub defeats: u32,
    pub draws: u32,
}

impl From<Tally> for ClanTally {
    fn from(tally: Tally) -> Self {
        Self { victories: tally.victories, defeats: tally.defeats, draws: tally.draws }
    }
}

/// Fiche d'un clan.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClanView {
    pub id: String,
    pub name: String,
    /// Sans crochets ; `null` : pas de tag connu.
    #[schema(required = true)]
    pub tag: Option<String>,
    pub status: ClanStatus,
    pub status_changed_at: String,
    pub created_by: MemberRef,
    pub created_at: String,
    pub updated_by: MemberRef,
    pub updated_at: String,
}

/// Un clan dans la liste, avec son bilan.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClanSummaryView {
    pub id: String,
    pub name: String,
    #[schema(required = true)]
    pub tag: Option<String>,
    pub status: ClanStatus,
    pub status_changed_at: String,
    pub tally: ClanTally,
    /// Dernier affrontement connu.
    #[schema(required = true)]
    pub last_clash_at: Option<String>,
    /// Notes du staff.
    pub notes: usize,
}

/// Liste des clans.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClanBoard {
    /// Par nom.
    pub clans: Vec<ClanSummaryView>,
    /// `clan.gerer` : ajouter, modifier, noter (membre du clan).
    pub can_manage: bool,
    /// `clan.statut` : statut et suppression.
    pub can_set_status: bool,
}

/// Note du staff.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClanNoteView {
    pub id: String,
    pub body: String,
    pub author: MemberRef,
    pub created_at: String,
}

/// Affrontement de l'historique.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClanClashView {
    pub source: ClanClashSource,
    /// Saisie (retirable), alerte ou op d'origine.
    pub source_id: String,
    pub at: String,
    #[schema(required = true)]
    pub outcome: Option<ClanOutcome>,
    pub title: String,
    /// Précision : clan attaquant, résultat de l'op, précision saisie.
    #[schema(required = true)]
    pub note: Option<String>,
}

/// Fiche complète d'un clan.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClanDetailView {
    pub clan: ClanView,
    /// La plus récente d'abord.
    pub notes: Vec<ClanNoteView>,
    /// Le plus récent d'abord.
    pub clashes: Vec<ClanClashView>,
    pub tally: ClanTally,
    pub can_manage: bool,
    pub can_set_status: bool,
}

fn clan_view(members: &Members, clan: &Clan) -> ClanView {
    ClanView {
        id: clan.id.clone(),
        name: clan.name.clone(),
        tag: clan.tag.clone(),
        status: clan.status().into(),
        status_changed_at: iso_db(clan.status_changed_at),
        created_by: members.get(&clan.created_by),
        created_at: iso_db(clan.created_at),
        updated_by: members.get(&clan.updated_by),
        updated_at: iso_db(clan.updated_at),
    }
}

fn summary_view(summary: &Summary) -> ClanSummaryView {
    let clan = &summary.clan;
    ClanSummaryView {
        id: clan.id.clone(),
        name: clan.name.clone(),
        tag: clan.tag.clone(),
        status: clan.status().into(),
        status_changed_at: iso_db(clan.status_changed_at),
        tally: summary.tally.into(),
        last_clash_at: summary.last_clash.map(iso_db),
        notes: summary.notes,
    }
}

fn note_view(members: &Members, note: &Note) -> ClanNoteView {
    ClanNoteView {
        id: note.id.clone(),
        body: note.body.clone(),
        author: members.get(&note.author_id),
        created_at: iso_db(note.created_at),
    }
}

fn clash_view(clash: &Clash) -> ClanClashView {
    let (source, source_id) = match &clash.source {
        Source::Manuel(id) => (ClanClashSource::Manuel, id.clone()),
        Source::Alerte(id) => (ClanClashSource::Alerte, id.clone()),
        Source::Op(id) => (ClanClashSource::Op, id.clone()),
    };
    ClanClashView {
        source,
        source_id,
        at: iso_db(clash.at),
        outcome: clash.result.map(ClanOutcome::from),
        title: clash.title.clone(),
        note: clash.detail.clone(),
    }
}

fn manual_view(clash: &ManualClash) -> ClanClashView {
    clash_view(&Clash::from(&clash.sighting()))
}

/// Message d'un parcours commun en erreur HTTP.
fn refused(message: String) -> ApiError {
    match message.as_str() {
        actions::NO_CLAN | actions::NO_NOTE | actions::NO_CLASH => ApiError::not_found(message),
        actions::NAME_TAKEN | actions::TAG_TAKEN => ApiError::new(StatusCode::CONFLICT, message),
        actions::STATUS_RESERVED => ApiError::forbidden(message),
        _ => ApiError::invalid(message),
    }
}

/// Droit d'écrire et appartenance au clan : rien au nom de quelqu'un d'extérieur.
async fn writer(ctx: &Ctx, session: &Session, guild: &str, perm: Perm) -> ApiResult<Id<GuildMarker>> {
    let guild_id = session.require(guild, perm)?;
    require_member(ctx, guild_id, session.viewer.id).await?;
    Ok(guild_id)
}

/// Clans adverses du serveur avec leur bilan (`clan.voir`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/clans", tag = "clans", operation_id = "getClans",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Liste des clans", body = ClanBoard),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn list(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require(&guild, Perm::ClanVoir)?;
    let summaries = actions::overview(&ctx.db, &guild_id.to_string()).await?;
    Ok(json(&ClanBoard {
        clans: summaries.iter().map(summary_view).collect(),
        can_manage: session.can(guild_id, Perm::ClanGerer),
        can_set_status: session.can(guild_id, Perm::ClanStatut),
    }))
}

fn detail_view(ctx: &Ctx, session: &Session, guild_id: Id<GuildMarker>, detail: &Detail) -> ClanDetailView {
    let members = Members::new(ctx, guild_id);
    ClanDetailView {
        clan: clan_view(&members, &detail.clan),
        notes: detail.notes.iter().map(|note| note_view(&members, note)).collect(),
        clashes: detail.clashes.iter().map(clash_view).collect(),
        tally: detail.tally.into(),
        can_manage: session.can(guild_id, Perm::ClanGerer),
        can_set_status: session.can(guild_id, Perm::ClanStatut),
    }
}

/// Fiche d'un clan : notes du staff et historique des affrontements (`clan.voir`).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/clans/{clan}", tag = "clans", operation_id = "getClan",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("clan" = String, Path, description = "Identifiant du clan"),
    ),
    responses(
        (status = 200, description = "Fiche du clan", body = ClanDetailView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Clan introuvable", body = super::ErrorBody),
    )
)]
pub async fn show(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, clan)): Path<(String, String)>,
) -> ApiResult {
    let guild_id = session.require(&guild, Perm::ClanVoir)?;
    let detail = actions::detail(&ctx.db, &guild_id.to_string(), clan.trim())
        .await?
        .ok_or_else(|| ApiError::not_found(actions::NO_CLAN))?;
    Ok(json(&detail_view(&ctx, &session, guild_id, &detail)))
}

/// Clan à ajouter.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClanInput {
    /// 40 caractères au plus.
    pub name: String,
    /// 2 à 8 lettres ou chiffres, crochets facultatifs ; absent ou vide : pas de tag.
    pub tag: Option<String>,
    /// Absent : neutre. Un autre statut demande `clan.statut`.
    pub status: Option<ClanStatus>,
}

/// Ajoute un clan (`clan.gerer`, membre du clan).
#[utoipa::path(
    post, path = "/api/guilds/{guild}/clans", tag = "clans", operation_id = "createClan",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = ClanInput,
    responses(
        (status = 201, description = "Clan ajouté", body = ClanView),
        (status = 403, description = "Droit insuffisant (un statut autre que neutre demande `clan.statut`)", body = super::ErrorBody),
        (status = 409, description = "Nom ou tag déjà pris", body = super::ErrorBody),
        (status = 422, description = "Nom ou tag invalide, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn create(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(body): JsonBody<ClanInput>,
) -> ApiResult {
    let guild_id = writer(&ctx, &session, &guild, Perm::ClanGerer).await?;
    let status = body.status.map_or(Status::Neutre, Status::from);
    let may_set_status = session.can(guild_id, Perm::ClanStatut);
    let me = session.viewer.id.to_string();
    let naming = (body.name.as_str(), body.tag.as_deref().unwrap_or_default());
    let clan =
        actions::create(&ctx, &guild_id.to_string(), naming, status, &me, may_set_status).await?.map_err(refused)?;
    record(&ctx, &session, guild_id, Entry::new(Action::ClanCreate, None, views::journal_clan(&clan))).await;
    Ok(created(&clan_view(&Members::new(&ctx, guild_id), &clan)))
}

/// Nom et tag d'un clan.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClanEdit {
    pub name: String,
    /// Absent, `null` ou vide : tag retiré.
    pub tag: Option<String>,
}

/// Renomme un clan ou change son tag (`clan.gerer`, membre du clan).
#[utoipa::path(
    put, path = "/api/guilds/{guild}/clans/{clan}", tag = "clans", operation_id = "editClan",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("clan" = String, Path, description = "Identifiant du clan"),
    ),
    request_body = ClanEdit,
    responses(
        (status = 200, description = "Fiche à jour", body = ClanView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Clan introuvable", body = super::ErrorBody),
        (status = 409, description = "Nom ou tag déjà pris", body = super::ErrorBody),
        (status = 422, description = "Nom ou tag invalide, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn edit(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, clan)): Path<(String, String)>,
    JsonBody(body): JsonBody<ClanEdit>,
) -> ApiResult {
    let guild_id = writer(&ctx, &session, &guild, Perm::ClanGerer).await?;
    let me = session.viewer.id.to_string();
    let naming = (body.name.as_str(), body.tag.as_deref().unwrap_or_default());
    let (before, after) =
        actions::edit(&ctx, &guild_id.to_string(), clan.trim(), naming, &me).await?.map_err(refused)?;
    record(&ctx, &session, guild_id, Entry::new(Action::ClanEdit, None, views::journal_edit(&before, &after))).await;
    Ok(json(&clan_view(&Members::new(&ctx, guild_id), &after)))
}

/// Statut voulu.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClanStatusInput {
    pub status: ClanStatus,
}

/// Change le statut d'un clan (`clan.statut`, membre du clan).
#[utoipa::path(
    put, path = "/api/guilds/{guild}/clans/{clan}/statut", tag = "clans", operation_id = "setClanStatus",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("clan" = String, Path, description = "Identifiant du clan"),
    ),
    request_body = ClanStatusInput,
    responses(
        (status = 200, description = "Fiche à jour", body = ClanView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Clan introuvable", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn set_status(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, clan)): Path<(String, String)>,
    JsonBody(body): JsonBody<ClanStatusInput>,
) -> ApiResult {
    let guild_id = writer(&ctx, &session, &guild, Perm::ClanStatut).await?;
    let me = session.viewer.id.to_string();
    let status = Status::from(body.status);
    let (before, clan) =
        actions::set_status(&ctx, &guild_id.to_string(), clan.trim(), status, &me).await?.map_err(refused)?;
    if before != status {
        let details = views::journal_status(&clan, before);
        record(&ctx, &session, guild_id, Entry::new(Action::ClanStatus, None, details)).await;
    }
    Ok(json(&clan_view(&Members::new(&ctx, guild_id), &clan)))
}

/// Supprime la fiche d'un clan, ses notes et ses saisies (`clan.statut`, membre du clan).
#[utoipa::path(
    delete, path = "/api/guilds/{guild}/clans/{clan}", tag = "clans", operation_id = "deleteClan",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("clan" = String, Path, description = "Identifiant du clan"),
    ),
    responses(
        (status = 204, description = "Fiche supprimée"),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Clan introuvable", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn delete(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, clan)): Path<(String, String)>,
) -> ApiResult {
    let guild_id = writer(&ctx, &session, &guild, Perm::ClanStatut).await?;
    let clan = actions::delete(&ctx, &guild_id.to_string(), clan.trim()).await?.map_err(refused)?;
    record(&ctx, &session, guild_id, Entry::new(Action::ClanDelete, None, views::journal_clan(&clan))).await;
    Ok(no_content())
}

/// Note à écrire.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClanNoteInput {
    /// 1000 caractères au plus.
    pub body: String,
}

/// Écrit une note du staff sur un clan (`clan.gerer`, membre du clan).
#[utoipa::path(
    post, path = "/api/guilds/{guild}/clans/{clan}/notes", tag = "clans", operation_id = "addClanNote",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("clan" = String, Path, description = "Identifiant du clan"),
    ),
    request_body = ClanNoteInput,
    responses(
        (status = 201, description = "Note ajoutée", body = ClanNoteView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Clan introuvable", body = super::ErrorBody),
        (status = 422, description = "Note vide ou trop longue, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn add_note(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, clan)): Path<(String, String)>,
    JsonBody(body): JsonBody<ClanNoteInput>,
) -> ApiResult {
    let guild_id = writer(&ctx, &session, &guild, Perm::ClanGerer).await?;
    let me = session.viewer.id.to_string();
    let (clan, note) =
        actions::add_note(&ctx, &guild_id.to_string(), clan.trim(), &body.body, &me).await?.map_err(refused)?;
    record(&ctx, &session, guild_id, Entry::new(Action::ClanNote, None, views::journal_note(&clan, &note))).await;
    Ok(created(&note_view(&Members::new(&ctx, guild_id), &note)))
}

/// Retire une note (`clan.gerer`, membre du clan).
#[utoipa::path(
    delete, path = "/api/guilds/{guild}/clans/{clan}/notes/{note}", tag = "clans", operation_id = "deleteClanNote",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("clan" = String, Path, description = "Identifiant du clan"),
        ("note" = String, Path, description = "Identifiant de la note"),
    ),
    responses(
        (status = 204, description = "Note retirée"),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Clan ou note introuvable", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn delete_note(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, clan, note)): Path<(String, String, String)>,
) -> ApiResult {
    let guild_id = writer(&ctx, &session, &guild, Perm::ClanGerer).await?;
    let (clan, note) =
        actions::delete_note(&ctx, &guild_id.to_string(), clan.trim(), note.trim()).await?.map_err(refused)?;
    let details = views::journal_note(&clan, &note);
    record(&ctx, &session, guild_id, Entry::new(Action::ClanNoteDelete, None, details)).await;
    Ok(no_content())
}

/// Affrontement à noter.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClanClashInput {
    pub outcome: ClanOutcome,
    /// Jour `YYYY-MM-DD` (heure de Paris) ; absent : maintenant.
    pub date: Option<String>,
    /// `HH:MM` ; absent : midi si la date est donnée.
    pub time: Option<String>,
    /// Précision, 200 caractères au plus.
    pub note: Option<String>,
}

/// Note un affrontement avec un clan (`clan.gerer`, membre du clan).
#[utoipa::path(
    post, path = "/api/guilds/{guild}/clans/{clan}/affrontements", tag = "clans", operation_id = "addClanClash",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("clan" = String, Path, description = "Identifiant du clan"),
    ),
    request_body = ClanClashInput,
    responses(
        (status = 201, description = "Affrontement noté", body = ClanClashView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Clan introuvable", body = super::ErrorBody),
        (status = 422, description = "Date invalide ou future, précision trop longue, ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn add_clash(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, clan)): Path<(String, String)>,
    JsonBody(body): JsonBody<ClanClashInput>,
) -> ApiResult {
    let guild_id = writer(&ctx, &session, &guild, Perm::ClanGerer).await?;
    let date = body.date.as_deref().map(str::trim).filter(|d| !d.is_empty()).map(french_day).transpose()?;
    let input = ClashInput {
        date: date.as_deref(),
        time: body.time.as_deref(),
        outcome: body.outcome.into(),
        note: body.note.as_deref(),
    };
    let me = session.viewer.id.to_string();
    let (clan, clash) =
        actions::add_clash(&ctx, &guild_id.to_string(), clan.trim(), input, &me).await?.map_err(refused)?;
    record(&ctx, &session, guild_id, Entry::new(Action::ClanClash, None, views::journal_clash(&clan, &clash))).await;
    Ok(created(&manual_view(&clash)))
}

/// Retire un affrontement saisi (`clan.gerer`, membre du clan) ; ceux des alertes et des ops restent.
#[utoipa::path(
    delete, path = "/api/guilds/{guild}/clans/{clan}/affrontements/{clash}", tag = "clans",
    operation_id = "deleteClanClash",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("clan" = String, Path, description = "Identifiant du clan"),
        ("clash" = String, Path, description = "Identifiant de la saisie"),
    ),
    responses(
        (status = 204, description = "Affrontement retiré"),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Clan ou saisie introuvable", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn delete_clash(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, clan, clash)): Path<(String, String, String)>,
) -> ApiResult {
    let guild_id = writer(&ctx, &session, &guild, Perm::ClanGerer).await?;
    let (clan, clash) =
        actions::delete_clash(&ctx, &guild_id.to_string(), clan.trim(), clash.trim()).await?.map_err(refused)?;
    let details = views::journal_clash(&clan, &clash);
    record(&ctx, &session, guild_id, Entry::new(Action::ClanClashDelete, None, details)).await;
    Ok(no_content())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_and_outcomes_keep_their_meaning_between_the_api_and_the_bot() {
        for status in Status::ALL {
            assert_eq!(Status::from(ClanStatus::from(status)), status);
        }
        for outcome in Outcome::ALL {
            assert_eq!(Outcome::from(ClanOutcome::from(outcome)), outcome);
        }
        assert_eq!(serde_json::to_value(ClanStatus::Treve).unwrap(), "treve");
    }
}
