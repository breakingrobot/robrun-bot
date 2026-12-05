//! Encyclopédie : fiches du jeu et barème des calculateurs. Lecture par le
//! clan (`encyclopedie.consulter`) ; corrections (`encyclopedie.modifier`, membre
//! du clan) journalisées, datées du jour, et poussées en direct aux pages ouvertes.
//! Discord lit la même base (`/encyclopedie`) : rien d'autre à rafraîchir.

use super::{
    ApiError, ApiResult, JsonBody, MemberRef, Members, Session, clan::record, created, iso_db, json, no_content,
    require_member,
};
use crate::{
    context::{Context, Ctx},
    events::Topic,
    modules::{
        audit::{Action, Entry},
        cycle::{JAIL_YEAR_COST, JAIL_YEARS_MAX},
        encyclopedie::{
            Bareme, FicheInput, Kind, check_bareme, check_fiche,
            service::{self, BaremeRow, Fiche, Saved},
        },
        permissions::Perm,
    },
    util::time::DbTime,
};
use axum::{
    Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, put},
};
use serde::{Deserialize, Serialize};
use twilight_model::id::{Id, marker::GuildMarker};
use utoipa::ToSchema;

pub fn routes() -> Router<Context> {
    Router::new()
        .route("/guilds/{guild}/encyclopedie", get(show))
        .route("/guilds/{guild}/encyclopedie/fiches", axum::routing::post(create))
        .route("/guilds/{guild}/encyclopedie/fiches/{fiche}", put(update).delete(delete))
        .route("/guilds/{guild}/encyclopedie/bareme", put(save_bareme))
}

/// Sorte de fiche.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum FicheKind {
    Objet,
    Troc,
    Braquage,
    Cle,
    Carte,
}

impl From<Kind> for FicheKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Objet => Self::Objet,
            Kind::Troc => Self::Troc,
            Kind::Braquage => Self::Braquage,
            Kind::Cle => Self::Cle,
            Kind::Carte => Self::Carte,
        }
    }
}

impl From<FicheKind> for Kind {
    fn from(kind: FicheKind) -> Self {
        match kind {
            FicheKind::Objet => Self::Objet,
            FicheKind::Troc => Self::Troc,
            FicheKind::Braquage => Self::Braquage,
            FicheKind::Cle => Self::Cle,
            FicheKind::Carte => Self::Carte,
        }
    }
}

/// Une fiche. Ce qui n'est pas connu vaut `null`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FicheView {
    pub id: String,
    pub kind: FicheKind,
    pub name: String,
    /// Prix de revente de base (objet, notoriété 1) ou butin (braquage), en $.
    #[schema(required = true)]
    pub price: Option<i64>,
    /// Braquage : temps pour tout ouvrir.
    #[schema(required = true)]
    pub duration_seconds: Option<i64>,
    /// Braquage : matériel.
    pub material: Vec<String>,
    /// Troc : ce que Lenny demande.
    #[schema(required = true)]
    pub gives: Option<String>,
    /// Carte : lien.
    #[schema(required = true)]
    pub url: Option<String>,
    #[schema(required = true)]
    pub notes: Option<String>,
    #[schema(required = true)]
    pub source: Option<String>,
    /// Jour de vérification, `AAAA-MM-JJ`.
    pub checked_on: String,
    /// `null` : fiche de départ, jamais corrigée.
    #[schema(required = true)]
    pub updated_by: Option<MemberRef>,
    pub updated_at: String,
}

/// Barème des calculateurs, et règle de prison (celle du cycle, non modifiable ici).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BaremeView {
    /// Multiplicateurs de revente des objets volés, notoriété 1 à 5, en %.
    pub stolen_percent: Vec<i64>,
    /// Multiplicateurs du cargo, notoriété 1 à 5, en %.
    pub cargo_percent: Vec<i64>,
    pub laundering_per_hour: i64,
    /// Défense retirée par un décodeur I, II, III.
    pub decoders: Vec<i64>,
    /// Défense ajoutée par un fusible I, II, III.
    pub fuses: Vec<i64>,
    pub decoder_seconds: i64,
    pub jail_year_cost: i64,
    pub jail_years_max: u32,
    pub checked_on: String,
    #[schema(required = true)]
    pub updated_by: Option<MemberRef>,
    pub updated_at: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EncyclopediePage {
    pub fiches: Vec<FicheView>,
    pub bareme: BaremeView,
    /// `encyclopedie.modifier`.
    pub can_edit: bool,
    /// `op.creer` : bouton « Lancer en op » des braquages.
    pub can_launch_op: bool,
}

fn fiche_view(members: &Members<'_>, fiche: &Fiche) -> FicheView {
    FicheView {
        id: fiche.id.clone(),
        kind: fiche.kind().into(),
        name: fiche.name.clone(),
        price: fiche.price,
        duration_seconds: fiche.duration_seconds,
        material: fiche.material(),
        gives: fiche.gives.clone(),
        url: fiche.url.clone(),
        notes: fiche.notes.clone(),
        source: fiche.source.clone(),
        checked_on: fiche.checked_on.to_string(),
        updated_by: fiche.updated_by.as_deref().map(|user| members.get(user)),
        updated_at: iso_db(fiche.updated_at),
    }
}

fn bareme_view(members: &Members<'_>, row: &BaremeRow) -> BaremeView {
    let b = &row.bareme;
    BaremeView {
        stolen_percent: b.stolen_percent.to_vec(),
        cargo_percent: b.cargo_percent.to_vec(),
        laundering_per_hour: b.laundering_per_hour,
        decoders: b.decoders.to_vec(),
        fuses: b.fuses.to_vec(),
        decoder_seconds: b.decoder_seconds,
        jail_year_cost: JAIL_YEAR_COST,
        jail_years_max: JAIL_YEARS_MAX,
        checked_on: row.checked_on.to_string(),
        updated_by: row.updated_by.as_deref().map(|user| members.get(user)),
        updated_at: iso_db(row.updated_at),
    }
}

/// Encyclopédie du serveur : fiches et barème (amorcés à la première lecture).
#[utoipa::path(
    get, path = "/api/guilds/{guild}/encyclopedie", tag = "encyclopedie", operation_id = "getEncyclopedie",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    responses(
        (status = 200, description = "Fiches et barème", body = EncyclopediePage),
        (status = 401, description = "Pas connecté", body = super::ErrorBody),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
    )
)]
pub async fn show(State(ctx): State<Context>, session: Session, Path(guild): Path<String>) -> ApiResult {
    let guild_id = session.require(&guild, Perm::EncyclopedieConsulter)?;
    let gid = guild_id.to_string();
    let members = Members::new(&ctx, guild_id);
    let fiches = service::fiches(&ctx.db, &gid).await?;
    let bareme = service::bareme(&ctx.db, &gid).await?;
    Ok(json(&EncyclopediePage {
        fiches: fiches.iter().map(|f| fiche_view(&members, f)).collect(),
        bareme: bareme_view(&members, &bareme),
        can_edit: session.can(guild_id, Perm::EncyclopedieModifier),
        can_launch_op: session.can(guild_id, Perm::OpCreer),
    }))
}

/// Fiche saisie sur le site. Seul le nom est obligatoire (et le lien d'une carte).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FicheInputBody {
    pub kind: FicheKind,
    /// 60 caractères au plus.
    pub name: String,
    pub price: Option<i64>,
    pub duration_seconds: Option<i64>,
    /// 10 objets au plus, 40 caractères chacun.
    #[serde(default)]
    pub material: Vec<String>,
    pub gives: Option<String>,
    /// `https://…`, obligatoire pour une carte.
    pub url: Option<String>,
    pub notes: Option<String>,
    pub source: Option<String>,
}

impl From<FicheInputBody> for FicheInput {
    fn from(body: FicheInputBody) -> Self {
        Self {
            kind: Some(body.kind.into()),
            name: body.name,
            price: body.price,
            duration_seconds: body.duration_seconds,
            material: body.material,
            gives: body.gives,
            url: body.url,
            notes: body.notes,
            source: body.source,
        }
    }
}

const DUPLICATE: &str = "Une fiche de cette sorte porte déjà ce nom : corrige-la plutôt.";
const NO_FICHE: &str = "Cette fiche n'existe pas (ou plus) sur ce serveur.";

/// Libellé du journal : « Braquage « Looty Bay Bank » ».
fn journal_label(kind: Kind, name: &str) -> String {
    format!("{} « {name} »", kind.label())
}

/// Écriture : droit de correction et appartenance au clan (rien au nom de quelqu'un d'extérieur).
async fn editor(ctx: &Ctx, session: &Session, guild: &str) -> ApiResult<Id<GuildMarker>> {
    let guild_id = session.require(guild, Perm::EncyclopedieModifier)?;
    require_member(ctx, guild_id, session.viewer.id).await?;
    Ok(guild_id)
}

/// Après une correction : journal et pages ouvertes rechargées.
async fn after_write(ctx: &Ctx, session: &Session, guild_id: Id<GuildMarker>, entry: Entry) {
    record(ctx, session, guild_id, entry).await;
    ctx.events.publish(guild_id, Topic::Encyclopedie);
}

/// Ajoute une fiche.
#[utoipa::path(
    post, path = "/api/guilds/{guild}/encyclopedie/fiches", tag = "encyclopedie", operation_id = "createFiche",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = FicheInputBody,
    responses(
        (status = 201, description = "Fiche ajoutée", body = FicheView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 409, description = "Même nom pour la même sorte", body = super::ErrorBody),
        (status = 422, description = "Saisie invalide ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn create(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(body): JsonBody<FicheInputBody>,
) -> ApiResult {
    let guild_id = editor(&ctx, &session, &guild).await?;
    let checked = check_fiche(&body.into()).map_err(ApiError::invalid)?;
    let me = session.viewer.id.to_string();
    let Saved::Done(fiche) = service::create(&ctx.db, &guild_id.to_string(), &checked, &me, DbTime::now()).await?
    else {
        return Err(ApiError::new(StatusCode::CONFLICT, DUPLICATE));
    };
    let entry =
        Entry::new(Action::EncyclopedieFiche, None, format!("Ajout : {}", journal_label(fiche.kind(), &fiche.name)));
    after_write(&ctx, &session, guild_id, entry).await;
    Ok(created(&fiche_view(&Members::new(&ctx, guild_id), &fiche)))
}

/// Corrige une fiche ; elle est datée du jour.
#[utoipa::path(
    put, path = "/api/guilds/{guild}/encyclopedie/fiches/{fiche}", tag = "encyclopedie", operation_id = "updateFiche",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("fiche" = String, Path, description = "Identifiant de la fiche"),
    ),
    request_body = FicheInputBody,
    responses(
        (status = 200, description = "Fiche corrigée", body = FicheView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Fiche introuvable", body = super::ErrorBody),
        (status = 409, description = "Même nom pour la même sorte", body = super::ErrorBody),
        (status = 422, description = "Saisie invalide ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn update(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, fiche)): Path<(String, String)>,
    JsonBody(body): JsonBody<FicheInputBody>,
) -> ApiResult {
    let guild_id = editor(&ctx, &session, &guild).await?;
    let checked = check_fiche(&body.into()).map_err(ApiError::invalid)?;
    let me = session.viewer.id.to_string();
    let saved = service::update(&ctx.db, &guild_id.to_string(), fiche.trim(), &checked, &me, DbTime::now()).await?;
    let fiche = match saved {
        None => return Err(ApiError::not_found(NO_FICHE)),
        Some(Saved::Duplicate) => return Err(ApiError::new(StatusCode::CONFLICT, DUPLICATE)),
        Some(Saved::Done(fiche)) => fiche,
    };
    let entry = Entry::new(
        Action::EncyclopedieFiche,
        None,
        format!("Correction : {}", journal_label(fiche.kind(), &fiche.name)),
    );
    after_write(&ctx, &session, guild_id, entry).await;
    Ok(json(&fiche_view(&Members::new(&ctx, guild_id), &fiche)))
}

/// Supprime une fiche (elle n'est pas recréée par l'amorçage).
#[utoipa::path(
    delete, path = "/api/guilds/{guild}/encyclopedie/fiches/{fiche}", tag = "encyclopedie", operation_id = "deleteFiche",
    params(
        ("guild" = String, Path, description = "Identifiant du serveur"),
        ("fiche" = String, Path, description = "Identifiant de la fiche"),
    ),
    responses(
        (status = 204, description = "Fiche supprimée"),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 404, description = "Fiche introuvable", body = super::ErrorBody),
        (status = 422, description = "Hors du clan", body = super::ErrorBody),
    )
)]
pub async fn delete(
    State(ctx): State<Context>,
    session: Session,
    Path((guild, fiche)): Path<(String, String)>,
) -> ApiResult {
    let guild_id = editor(&ctx, &session, &guild).await?;
    let Some(gone) = service::delete(&ctx.db, &guild_id.to_string(), fiche.trim()).await? else {
        return Err(ApiError::not_found(NO_FICHE));
    };
    let entry = Entry::new(Action::EncyclopedieSuppression, None, journal_label(gone.kind(), &gone.name));
    after_write(&ctx, &session, guild_id, entry).await;
    Ok(no_content())
}

/// Barème saisi : listes de 5 (notoriété) ou de 3 (décodeurs, fusibles) valeurs.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BaremeInput {
    pub stolen_percent: Vec<i64>,
    pub cargo_percent: Vec<i64>,
    pub laundering_per_hour: i64,
    pub decoders: Vec<i64>,
    pub fuses: Vec<i64>,
    pub decoder_seconds: i64,
}

impl BaremeInput {
    fn read(self) -> Result<Bareme, String> {
        let five = |values: Vec<i64>| {
            values.try_into().map_err(|_| "Il faut une valeur par niveau de notoriété (5).".to_owned())
        };
        let three =
            |values: Vec<i64>| values.try_into().map_err(|_| "Il faut une valeur pour I, II et III.".to_owned());
        let bareme = Bareme {
            stolen_percent: five(self.stolen_percent)?,
            cargo_percent: five(self.cargo_percent)?,
            laundering_per_hour: self.laundering_per_hour,
            decoders: three(self.decoders)?,
            fuses: three(self.fuses)?,
            decoder_seconds: self.decoder_seconds,
        };
        check_bareme(&bareme)?;
        Ok(bareme)
    }
}

/// Corrige le barème des calculateurs ; il est daté du jour.
#[utoipa::path(
    put, path = "/api/guilds/{guild}/encyclopedie/bareme", tag = "encyclopedie", operation_id = "saveBareme",
    params(("guild" = String, Path, description = "Identifiant du serveur")),
    request_body = BaremeInput,
    responses(
        (status = 200, description = "Barème corrigé", body = BaremeView),
        (status = 403, description = "Droit insuffisant", body = super::ErrorBody),
        (status = 422, description = "Valeur hors bornes ou hors du clan", body = super::ErrorBody),
    )
)]
pub async fn save_bareme(
    State(ctx): State<Context>,
    session: Session,
    Path(guild): Path<String>,
    JsonBody(body): JsonBody<BaremeInput>,
) -> ApiResult {
    let guild_id = editor(&ctx, &session, &guild).await?;
    let bareme = body.read().map_err(ApiError::invalid)?;
    let me = session.viewer.id.to_string();
    let row = service::save_bareme(&ctx.db, &guild_id.to_string(), &bareme, &me, DbTime::now()).await?;
    let entry = Entry::new(
        Action::EncyclopedieBareme,
        None,
        format!(
            "Revente {} %, cargo {} %, blanchiment {} $/h, décodeurs {:?}, fusibles {:?}, pose {} s",
            crate::modules::encyclopedie::format_list(&bareme.stolen_percent),
            crate::modules::encyclopedie::format_list(&bareme.cargo_percent),
            bareme.laundering_per_hour,
            bareme.decoders,
            bareme.fuses,
            bareme.decoder_seconds
        ),
    );
    after_write(&ctx, &session, guild_id, entry).await;
    Ok(json(&bareme_view(&Members::new(&ctx, guild_id), &row)))
}
