//! Spécification OpenAPI 3.1 de l'API (`GET /api/openapi.json`), d'où
//! l'interface génère son client TypeScript. Les formes suivent
//! `ui/src/api/types.ts` ; le fichier `ui/openapi.json` est vérifié par un test
//! (`UPDATE_OPENAPI=1 cargo test openapi_spec_is_up_to_date` pour le régénérer).

use super::{RoleRef, journal, live, me, permissions, sante, tickets};
use crate::modules::permissions::{Level, Perm};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use utoipa::{
    OpenApi, PartialSchema, ToSchema,
    openapi::{
        RefOr, Schema,
        schema::{ObjectBuilder, SchemaType, Type},
    },
};

/// Chaîne limitée à des valeurs fixes (union de littéraux côté TypeScript).
fn string_enum<I: IntoIterator<Item = &'static str>>(description: &str, values: I) -> RefOr<Schema> {
    ObjectBuilder::new()
        .schema_type(SchemaType::Type(Type::String))
        .description(Some(description))
        .enum_values(Some(values))
        .into()
}

macro_rules! string_enum {
    ($name:ident, $description:literal, [$($value:literal),+ $(,)?]) => {
        #[doc = $description]
        pub struct $name;

        impl PartialSchema for $name {
            fn schema() -> RefOr<Schema> {
                string_enum($description, [$($value),+])
            }
        }

        impl ToSchema for $name {
            fn name() -> Cow<'static, str> {
                Cow::Borrowed(stringify!($name))
            }
        }
    };
}

/// Clé d'action soumise à permission (`perms!`).
pub struct PermKey;

impl PartialSchema for PermKey {
    fn schema() -> RefOr<Schema> {
        string_enum("Clé d'action soumise à permission.", Perm::ALL.iter().map(|p| p.key()))
    }
}

impl ToSchema for PermKey {
    fn name() -> Cow<'static, str> {
        Cow::Borrowed("Perm")
    }
}

/// Niveau de permission.
pub struct LevelKey;

impl PartialSchema for LevelKey {
    fn schema() -> RefOr<Schema> {
        string_enum("Niveau de permission, du plus ouvert au plus restreint.", Level::ALL.iter().map(|l| l.as_str()))
    }
}

impl ToSchema for LevelKey {
    fn name() -> Cow<'static, str> {
        Cow::Borrowed("Level")
    }
}

string_enum!(TicketStatus, "Statut d'un ticket.", ["OPEN", "CLOSED", "SUSPENDED"]);
string_enum!(LogKind, "Type d'un message de log.", ["user", "staff", "internal", "command", "system", "danger"]);
string_enum!(ModuleStatus, "État d'un module.", ["ok", "incomplete", "off"]);
string_enum!(HealthLevel, "Gravité d'un événement du journal.", ["WARN", "ERROR"]);

/// Schéma d'une page (`Page<T>` du contrat) : un type nommé par liste, pour que
/// les éléments restent des références (`JournalEntry`…) dans le client généré.
macro_rules! page_schema {
    ($name:ident, $item:ty) => {
        #[derive(ToSchema)]
        #[serde(rename_all = "camelCase")]
        #[allow(dead_code)]
        pub struct $name {
            items: Vec<$item>,
            total: i64,
            /// 1 = première page.
            page: i64,
            page_size: i64,
        }
    };
}

page_schema!(JournalEntryPage, journal::JournalEntry);
page_schema!(TicketPage, tickets::TicketRow);

// ---------------------------------------------------------------------------
// État de la configuration (même forme JSON que `modules::status`).

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfigCheck {
    pub label: String,
    pub ok: bool,
    #[schema(required = true)]
    pub detail: Option<String>,
    /// Commande Discord pour corriger.
    #[schema(required = true)]
    pub fix: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfigModule {
    pub key: String,
    pub label: String,
    #[schema(value_type = ModuleStatus)]
    pub status: String,
    pub checks: Vec<ConfigCheck>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfigStatus {
    pub modules: Vec<ConfigModule>,
}

// ---------------------------------------------------------------------------

#[derive(OpenApi)]
#[openapi(
    info(
        title = "API du bot",
        version = "1.0.0",
        description = "API JSON du site (`/api`). Écritures : en-têtes `Content-Type: application/json` et `X-Requested-With: fetch` obligatoires."
    ),
    paths(
        me::me,
        journal::journal,
        permissions::show,
        permissions::update,
        super::reglages::config_get,
        tickets::list,
        tickets::staff,
        tickets::log,
        // Mise à jour en direct et santé.
        live::events,
        sante::health,
        // Lot 1 : accueil en direct, cycles, équipes, membres.
        super::accueil::home,
        super::cycles::list,
        super::cycles::show,
        super::cycles::open,
        super::cycles::set_wipe,
        super::cycles::close,
        super::cycles::set_goal,
        super::cycles::propose,
        super::cycles::cast_vote,
        super::equipes::show,
        super::equipes::create,
        super::equipes::join,
        super::equipes::leave,
        super::equipes::edit,
        super::equipes::set_captain,
        super::equipes::delete,
        super::equipes::renew,
        super::equipes::reserve_join,
        super::equipes::reserve_leave,
        super::equipes::autofill,
        super::membres::list,
        super::membres::show,
        super::membres::set_hidden,
        super::membres::unlink,
        super::membres::link_for,
        super::membres::set_slot,
        super::activite::heatmap,
        // Lot 2 : ops et présences.
        super::ops::show,
        super::ops::create,
        super::ops::answer,
        super::ops::close,
        super::ops::calendar,
        super::absences::mine,
        super::absences::create,
        super::absences::delete,
        super::absences::attendance,
        super::raid::show,
        super::raid::save_base,
        super::raid::raise,
        super::raid::respond,
        super::raid::close,
        super::raid::set_defense,
        super::cibles::show,
        super::cibles::capture,
        super::cibles::update,
        super::cibles::set_status,
        super::cibles::set_interest,
        super::cibles::convert,
        super::cibles::export,
        super::clans::list,
        super::clans::show,
        super::clans::create,
        super::clans::edit,
        super::clans::set_status,
        super::clans::delete,
        super::clans::add_note,
        super::clans::delete_note,
        super::clans::add_clash,
        super::clans::delete_clash,
        super::minuteurs::show,
        super::minuteurs::start,
        super::minuteurs::stop,
        super::minuteurs::relaunch,
        super::minuteurs::save_upgrades,
        super::minuteurs::save_setting,
        super::mates::show,
        super::mates::launch,
        super::mates::join,
        super::mates::leave,
        super::mates::close,
        super::mates::set_subscriptions,
        super::notifications::show,
        super::notifications::set_choice,
        super::notifications::set_quiet,
        super::notifications::clear_quiet,
        super::notifications::set_default,
        super::sanctions::show,
        super::sanctions::create,
        super::sanctions::lift,
        // Lot 3 : encyclopédie.
        super::encyclopedie::show,
        super::encyclopedie::create,
        super::encyclopedie::update,
        super::encyclopedie::delete,
        super::encyclopedie::save_bareme,
        super::bonsplans::show,
        super::bonsplans::propose,
        super::bonsplans::review,
        super::bonsplans::vote,
        super::bonsplans::withdraw,
        // Lot 3 : annonces Steam.
        super::annonces::show,
        super::annonces::summarize,
        // Lot 3 : classements.
        super::stats::show,
        super::stats::declare,
        super::page_publique::show,
        super::page_publique::settings,
        super::page_publique::update,
        // Accueil : messages de bienvenue et de départ.
        super::reglages_accueil::settings,
        super::reglages_accueil::update,
        super::annonces_staff::publish,
        super::infos::show,
        super::infos::update,
        super::districts::list,
        super::districts::correct,
        super::districts::remove,
    ),
    components(schemas(PermKey, LevelKey, RoleRef, ConfigStatus)),
    tags(
        (name = "session", description = "Connexion et droits"),
        (name = "journal", description = "Journal du staff"),
        (name = "reglages", description = "Permissions et état de la configuration"),
        (name = "tickets", description = "Tickets (module ticket)"),
        (name = "accueil", description = "Accueil en direct : qui est en jeu, cycles, équipes en jeu"),
        (name = "cycles", description = "Cycles, objectifs du jour et vote du prochain serveur de jeu"),
        (name = "equipes", description = "Équipes, réserve et créneaux"),
        (name = "membres", description = "Membres, comptes Steam et temps de jeu"),
        (name = "ops", description = "Ops du clan, réponses, absences et assiduité"),
        (name = "raid", description = "Alerte raid : bases des équipes, alertes, défenseurs"),
        (name = "cibles", description = "Cibles de raid : galerie, statut, intérêt, conversion en op, export"),
        (name = "clans", description = "Clans adverses : statut, tag, notes du staff, affrontements"),
        (name = "minuteurs", description = "Minuteurs de production, améliorations et durées de référence"),
        (name = "mates", description = "Recherche de mates : recherches de groupe, abonnements, joueurs seuls en jeu"),
        (name = "notifications", description = "Notifications personnelles, heures de silence, défauts du staff"),
        (name = "sanctions", description = "Sanctions : avertissements, notes, levées"),
        (name = "encyclopedie", description = "Encyclopédie : fiches du jeu et barème des calculateurs"),
        (name = "bonsplans", description = "Bons plans : propositions, relecture du staff, votes"),
        (name = "annonces", description = "Annonces Steam du jeu, résumés et annonces du staff"),
        (name = "stats", description = "Classements, distinctions de fin de cycle, années de prison déclarées"),
        (name = "public", description = "Page publique du clan, lisible sans connexion"),
        (name = "infos", description = "Panneaux d'information : règlement, aide, recrutement, acceptations"),
    )
)]
pub struct ApiDoc;

/// Spécification en JSON lisible (ordre stable : clés triées).
pub fn spec_json() -> String {
    let value = serde_json::to_value(ApiDoc::openapi()).expect("spécification sérialisable");
    let mut text = serde_json::to_string_pretty(&value).expect("spécification sérialisable");
    text.push('\n');
    text
}

/// `GET /api/openapi.json` : public, la spécification ne contient aucune donnée.
pub async fn serve() -> Response {
    ([(axum::http::header::CONTENT_TYPE, "application/json; charset=utf-8")], spec_json()).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openapi_spec_is_up_to_date() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/openapi.json");
        let spec = spec_json();
        if std::env::var("UPDATE_OPENAPI").is_ok_and(|v| v == "1") {
            std::fs::write(&path, &spec).unwrap();
            return;
        }
        let current = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            current == spec,
            "ui/openapi.json n'est plus à jour : UPDATE_OPENAPI=1 cargo test openapi_spec_is_up_to_date"
        );
    }

    #[test]
    fn spec_follows_the_contract() {
        let spec: serde_json::Value = serde_json::from_str(&spec_json()).unwrap();
        assert_eq!(spec["openapi"], "3.1.0");
        let operation = &spec["paths"]["/api/guilds/{guild}/journal"]["get"];
        assert_eq!(operation["operationId"], "getJournal");
        let schemas = &spec["components"]["schemas"];
        assert_eq!(schemas["Perm"]["enum"][0], "membre.fiche");
        assert_eq!(schemas["Level"]["enum"], serde_json::json!(["membre", "grade", "lead", "admin"]));
        assert!(schemas["ApiError"]["required"] == serde_json::json!(["error"]));
    }
}
