//! Base des clans adverses : fiches, notes du staff, affrontements saisis, et
//! affrontements candidats tirés des alertes raid et des ops closes. Toute
//! requête est bornée au serveur (`"guildId"`).

use super::{Outcome, Sighting, Source, Status};
use crate::modules::{ops, raid};
use crate::util::ids::new_id;
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

const CLAN_COLUMNS: &str = r#""id", "guildId", "name", "tag", "status", "statusChangedAt", "createdById", "createdAt",
    "updatedById", "updatedAt""#;
const NOTE_COLUMNS: &str = r#""id", "clanId", "authorId", "body", "createdAt""#;
const CLASH_COLUMNS: &str = r#""id", "clanId", "occurredAt", "outcome", "note", "createdById", "createdAt""#;

/// Alertes raid et ops closes parcourues pour retrouver les affrontements.
pub const SCAN_LIMIT: i64 = 500;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Clan {
    pub id: String,
    #[sqlx(rename = "guildId")]
    pub guild_id: String,
    pub name: String,
    pub tag: Option<String>,
    status: String,
    #[sqlx(rename = "statusChangedAt")]
    pub status_changed_at: DbTime,
    #[sqlx(rename = "createdById")]
    pub created_by: String,
    #[sqlx(rename = "createdAt")]
    pub created_at: DbTime,
    #[sqlx(rename = "updatedById")]
    pub updated_by: String,
    #[sqlx(rename = "updatedAt")]
    pub updated_at: DbTime,
}

impl Clan {
    /// Statut inconnu en base : neutre.
    pub fn status(&self) -> Status {
        Status::from_code(&self.status).unwrap_or(Status::Neutre)
    }

    /// « [KRA] Les Krakens ».
    pub fn display(&self) -> String {
        super::display_name(&self.name, self.tag.as_deref())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Note {
    pub id: String,
    #[sqlx(rename = "clanId")]
    pub clan_id: String,
    #[sqlx(rename = "authorId")]
    pub author_id: String,
    pub body: String,
    #[sqlx(rename = "createdAt")]
    pub created_at: DbTime,
}

/// Affrontement saisi par le staff.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct ManualClash {
    pub id: String,
    #[sqlx(rename = "clanId")]
    pub clan_id: String,
    #[sqlx(rename = "occurredAt")]
    pub occurred_at: DbTime,
    outcome: String,
    pub note: Option<String>,
    #[sqlx(rename = "createdById")]
    pub created_by: String,
    #[sqlx(rename = "createdAt")]
    pub created_at: DbTime,
}

impl ManualClash {
    /// Issue inconnue en base : match nul.
    pub fn outcome(&self) -> Outcome {
        Outcome::from_code(&self.outcome).unwrap_or(Outcome::Nul)
    }

    pub fn sighting(&self) -> Sighting {
        Sighting {
            source: Source::Manuel(self.id.clone()),
            clan_id: Some(self.clan_id.clone()),
            at: self.occurred_at,
            result: Some(self.outcome()),
            text: String::new(),
            title: "Affrontement noté par le staff".to_owned(),
            detail: self.note.clone(),
        }
    }
}

/// Résultat d'une création ou d'une modification de fiche.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saved {
    Clan(Box<Clan>),
    NameTaken,
    TagTaken,
    NotFound,
}

/// Un autre clan du serveur porte-t-il déjà ce nom ou ce tag ?
async fn taken(db: &SqlitePool, guild: &str, name: &str, tag: Option<&str>, except: &str) -> Result<Option<Saved>> {
    let (by_name, by_tag): (i64, i64) = sqlx::query_as(
        r#"SELECT COUNT(*) FILTER (WHERE "name" = ?2 COLLATE NOCASE),
                  COUNT(*) FILTER (WHERE ?3 IS NOT NULL AND "tag" = ?3 COLLATE NOCASE)
           FROM "RivalClan" WHERE "guildId" = ?1 AND "id" <> ?4"#,
    )
    .bind(guild)
    .bind(name)
    .bind(tag)
    .bind(except)
    .fetch_one(db)
    .await?;
    Ok(if by_name > 0 {
        Some(Saved::NameTaken)
    } else if by_tag > 0 {
        Some(Saved::TagTaken)
    } else {
        None
    })
}

/// Une écriture refusée par un index unique (deux saisies simultanées) : dit lequel.
async fn on_conflict(
    db: &SqlitePool,
    guild: &str,
    name: &str,
    tag: Option<&str>,
    except: &str,
    error: sqlx::Error,
) -> Result<Saved> {
    match &error {
        sqlx::Error::Database(db_error) if db_error.is_unique_violation() => {
            Ok(taken(db, guild, name, tag, except).await?.unwrap_or(Saved::NameTaken))
        }
        _ => Err(error.into()),
    }
}

/// Nouvelle fiche, nom et tag déjà vérifiés (voir `parse_name`, `parse_tag`).
pub async fn create(
    db: &SqlitePool,
    guild: &str,
    (name, tag): (&str, Option<&str>),
    status: Status,
    by: &str,
    now: DbTime,
) -> Result<Saved> {
    if let Some(refused) = taken(db, guild, name, tag, "").await? {
        return Ok(refused);
    }
    let id = new_id();
    let inserted = sqlx::query(
        r#"INSERT INTO "RivalClan" ("id", "guildId", "name", "tag", "status", "statusChangedAt", "createdById",
                                    "createdAt", "updatedById", "updatedAt")
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?6, ?7, ?6)"#,
    )
    .bind(&id)
    .bind(guild)
    .bind(name)
    .bind(tag)
    .bind(status.code())
    .bind(now)
    .bind(by)
    .execute(db)
    .await;
    if let Err(error) = inserted {
        return on_conflict(db, guild, name, tag, "", error).await;
    }
    Ok(get(db, guild, &id).await?.map_or(Saved::NotFound, |clan| Saved::Clan(Box::new(clan))))
}

/// Renomme ou change le tag d'une fiche.
pub async fn update(
    db: &SqlitePool,
    guild: &str,
    id: &str,
    (name, tag): (&str, Option<&str>),
    by: &str,
    now: DbTime,
) -> Result<Saved> {
    if get(db, guild, id).await?.is_none() {
        return Ok(Saved::NotFound);
    }
    if let Some(refused) = taken(db, guild, name, tag, id).await? {
        return Ok(refused);
    }
    let updated = sqlx::query(
        r#"UPDATE "RivalClan" SET "name" = ?, "tag" = ?, "updatedById" = ?, "updatedAt" = ?
           WHERE "guildId" = ? AND "id" = ?"#,
    )
    .bind(name)
    .bind(tag)
    .bind(by)
    .bind(now)
    .bind(guild)
    .bind(id)
    .execute(db)
    .await;
    if let Err(error) = updated {
        return on_conflict(db, guild, name, tag, id, error).await;
    }
    Ok(get(db, guild, id).await?.map_or(Saved::NotFound, |clan| Saved::Clan(Box::new(clan))))
}

/// Change le statut ; renvoie l'ancien et la fiche, `None` si le clan n'est pas de ce serveur.
pub async fn set_status(
    db: &SqlitePool,
    guild: &str,
    id: &str,
    status: Status,
    by: &str,
    now: DbTime,
) -> Result<Option<(Status, Clan)>> {
    let Some(before) = get(db, guild, id).await? else { return Ok(None) };
    if before.status() != status {
        sqlx::query(
            r#"UPDATE "RivalClan" SET "status" = ?, "statusChangedAt" = ?, "updatedById" = ?, "updatedAt" = ?
               WHERE "guildId" = ? AND "id" = ?"#,
        )
        .bind(status.code())
        .bind(now)
        .bind(by)
        .bind(now)
        .bind(guild)
        .bind(id)
        .execute(db)
        .await?;
    }
    Ok(get(db, guild, id).await?.map(|clan| (before.status(), clan)))
}

/// Supprime une fiche, ses notes et ses saisies ; `None` si le clan n'est pas de ce serveur.
pub async fn delete(db: &SqlitePool, guild: &str, id: &str) -> Result<Option<Clan>> {
    let Some(clan) = get(db, guild, id).await? else { return Ok(None) };
    sqlx::query(r#"DELETE FROM "RivalClan" WHERE "guildId" = ? AND "id" = ?"#).bind(guild).bind(id).execute(db).await?;
    Ok(Some(clan))
}

pub async fn get(db: &SqlitePool, guild: &str, id: &str) -> Result<Option<Clan>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {CLAN_COLUMNS} FROM "RivalClan" WHERE "guildId" = ? AND "id" = ?"#
    )))
    .bind(guild)
    .bind(id)
    .fetch_optional(db)
    .await?)
}

/// Clans du serveur, par nom.
pub async fn list(db: &SqlitePool, guild: &str) -> Result<Vec<Clan>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {CLAN_COLUMNS} FROM "RivalClan" WHERE "guildId" = ? ORDER BY "name" COLLATE NOCASE, "id""#
    )))
    .bind(guild)
    .fetch_all(db)
    .await?)
}

/// Ajoute une note ; `None` si le clan n'est pas de ce serveur.
pub async fn add_note(
    db: &SqlitePool,
    guild: &str,
    clan_id: &str,
    author: &str,
    body: &str,
    now: DbTime,
) -> Result<Option<Note>> {
    let id = new_id();
    let done = sqlx::query(
        r#"INSERT INTO "RivalClanNote" ("id", "guildId", "clanId", "authorId", "body", "createdAt")
           SELECT ?, "guildId", "id", ?, ?, ? FROM "RivalClan" WHERE "guildId" = ? AND "id" = ?"#,
    )
    .bind(&id)
    .bind(author)
    .bind(body)
    .bind(now)
    .bind(guild)
    .bind(clan_id)
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Ok(None);
    }
    Ok(notes(db, guild, clan_id).await?.into_iter().find(|note| note.id == id))
}

/// Notes d'un clan, la plus récente d'abord.
pub async fn notes(db: &SqlitePool, guild: &str, clan_id: &str) -> Result<Vec<Note>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {NOTE_COLUMNS} FROM "RivalClanNote" WHERE "guildId" = ? AND "clanId" = ?
           ORDER BY "createdAt" DESC, "id""#
    )))
    .bind(guild)
    .bind(clan_id)
    .fetch_all(db)
    .await?)
}

/// Retire une note ; `None` si elle n'est pas de ce clan sur ce serveur.
pub async fn delete_note(db: &SqlitePool, guild: &str, clan_id: &str, note_id: &str) -> Result<Option<Note>> {
    let Some(note) = notes(db, guild, clan_id).await?.into_iter().find(|note| note.id == note_id) else {
        return Ok(None);
    };
    sqlx::query(r#"DELETE FROM "RivalClanNote" WHERE "guildId" = ? AND "clanId" = ? AND "id" = ?"#)
        .bind(guild)
        .bind(clan_id)
        .bind(note_id)
        .execute(db)
        .await?;
    Ok(Some(note))
}

/// Affrontement à noter.
pub struct NewClash<'a> {
    pub at: DbTime,
    pub outcome: Outcome,
    pub note: Option<&'a str>,
    pub by: &'a str,
}

/// Note un affrontement ; `None` si le clan n'est pas de ce serveur.
pub async fn add_clash(
    db: &SqlitePool,
    guild: &str,
    clan_id: &str,
    new: NewClash<'_>,
    now: DbTime,
) -> Result<Option<ManualClash>> {
    let id = new_id();
    let done = sqlx::query(
        r#"INSERT INTO "RivalClanClash" ("id", "guildId", "clanId", "occurredAt", "outcome", "note", "createdById",
                                         "createdAt")
           SELECT ?, "guildId", "id", ?, ?, ?, ?, ? FROM "RivalClan" WHERE "guildId" = ? AND "id" = ?"#,
    )
    .bind(&id)
    .bind(new.at)
    .bind(new.outcome.code())
    .bind(new.note)
    .bind(new.by)
    .bind(now)
    .bind(guild)
    .bind(clan_id)
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Ok(None);
    }
    Ok(manual_clashes(db, guild, Some(clan_id)).await?.into_iter().find(|clash| clash.id == id))
}

/// Affrontements saisis, d'un clan ou de tout le serveur, le plus récent d'abord.
pub async fn manual_clashes(db: &SqlitePool, guild: &str, clan_id: Option<&str>) -> Result<Vec<ManualClash>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"SELECT {CLASH_COLUMNS} FROM "RivalClanClash" WHERE "guildId" = ? AND (? IS NULL OR "clanId" = ?)
           ORDER BY "occurredAt" DESC, "id""#
    )))
    .bind(guild)
    .bind(clan_id)
    .bind(clan_id)
    .fetch_all(db)
    .await?)
}

/// Retire un affrontement saisi ; `None` s'il n'est pas de ce clan sur ce serveur.
pub async fn delete_clash(db: &SqlitePool, guild: &str, clan_id: &str, clash_id: &str) -> Result<Option<ManualClash>> {
    let Some(clash) = manual_clashes(db, guild, Some(clan_id)).await?.into_iter().find(|c| c.id == clash_id) else {
        return Ok(None);
    };
    sqlx::query(r#"DELETE FROM "RivalClanClash" WHERE "guildId" = ? AND "clanId" = ? AND "id" = ?"#)
        .bind(guild)
        .bind(clan_id)
        .bind(clash_id)
        .execute(db)
        .await?;
    Ok(Some(clash))
}

/// Alerte raid close comme affrontement candidat : seulement repoussée ou
/// raidée, avec un clan attaquant (une fausse alerte n'affronte personne).
pub fn alert_sighting(alert: &raid::service::Alert) -> Option<Sighting> {
    let result = match alert.outcome()? {
        raid::Outcome::Repousse => Outcome::Victoire,
        raid::Outcome::Raidee => Outcome::Defaite,
        raid::Outcome::FausseAlerte => return None,
    };
    let attacker = alert.attacker.clone().filter(|a| !a.trim().is_empty())?;
    Some(Sighting {
        source: Source::Alerte(alert.id.clone()),
        clan_id: None,
        at: alert.raised_at,
        result: Some(result),
        text: attacker.clone(),
        title: format!("Raid sur la base de {}", alert.team_name),
        detail: Some(format!("Attaquant : {attacker}")),
    })
}

/// Op close comme affrontement candidat : réussie ou échouée (une op annulée
/// n'a pas eu lieu). Le clan est cherché dans le titre et le résultat.
pub fn op_sighting(op: &ops::service::Op) -> Option<Sighting> {
    let result = match op.outcome()? {
        ops::Outcome::Reussie => Outcome::Victoire,
        ops::Outcome::Echouee => Outcome::Defaite,
        ops::Outcome::Annulee => return None,
    };
    let note = op.result_note.clone().filter(|n| !n.trim().is_empty());
    Some(Sighting {
        source: Source::Op(op.id.clone()),
        clan_id: None,
        at: op.starts_at,
        result: Some(result),
        text: format!("{} {}", op.title, note.as_deref().unwrap_or_default()),
        title: format!("{} {}", op.kind().emoji(), op.title),
        detail: note,
    })
}

/// Tous les affrontements candidats du serveur : saisies du staff, alertes raid
/// et ops closes récentes.
pub async fn sightings(db: &SqlitePool, guild: &str) -> Result<Vec<Sighting>> {
    let mut all: Vec<Sighting> = manual_clashes(db, guild, None).await?.iter().map(ManualClash::sighting).collect();
    all.extend(raid::service::history(db, guild, SCAN_LIMIT).await?.iter().filter_map(alert_sighting));
    all.extend(ops::service::closed(db, guild, SCAN_LIMIT).await?.iter().filter_map(op_sighting));
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::ops::service::Op;
    use crate::modules::raid::service::Alert;

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("clans-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    fn at(day: i8, hour: i8) -> DbTime {
        crate::util::time::utc(2026, 12, day, hour, 0, 0)
    }

    async fn krakens(db: &SqlitePool, guild: &str) -> Clan {
        let Saved::Clan(clan) =
            create(db, guild, ("Les Krakens", Some("KRA")), Status::Hostile, "u1", at(1, 10)).await.unwrap()
        else {
            panic!("fiche")
        };
        *clan
    }

    #[tokio::test]
    async fn a_clan_has_one_name_and_one_tag_per_server() {
        let (db, dir) = temp_db().await;
        let clan = krakens(&db, "g1").await;
        assert_eq!((clan.display(), clan.status()), ("[KRA] Les Krakens".to_owned(), Status::Hostile));
        let twin = create(&db, "g1", ("les krakens", None), Status::Neutre, "u1", at(1, 11)).await.unwrap();
        assert_eq!(twin, Saved::NameTaken);
        let same_tag = create(&db, "g1", ("Autres", Some("kra")), Status::Neutre, "u1", at(1, 11)).await.unwrap();
        assert_eq!(same_tag, Saved::TagTaken);
        // Un autre serveur a ses propres clans, même homonymes.
        assert!(matches!(
            create(&db, "g2", ("Les Krakens", Some("KRA")), Status::Allie, "x", at(1, 11)).await.unwrap(),
            Saved::Clan(_)
        ));
        assert_eq!(list(&db, "g1").await.unwrap(), vec![clan.clone()]);
        assert_eq!(get(&db, "g2", &clan.id).await.unwrap(), None);

        let Saved::Clan(zoo) = create(&db, "g1", ("Zoo", None), Status::Neutre, "u1", at(1, 12)).await.unwrap() else {
            panic!("fiche")
        };
        assert_eq!(update(&db, "g1", &zoo.id, ("Les Krakens", None), "u2", at(2, 9)).await.unwrap(), Saved::NameTaken);
        assert_eq!(update(&db, "g1", &zoo.id, ("Zoo", Some("KRA")), "u2", at(2, 9)).await.unwrap(), Saved::TagTaken);
        assert_eq!(update(&db, "g2", &zoo.id, ("Zoo", None), "u2", at(2, 9)).await.unwrap(), Saved::NotFound);
        let Saved::Clan(renamed) = update(&db, "g1", &zoo.id, ("Le Zoo", Some("ZOO")), "u2", at(2, 9)).await.unwrap()
        else {
            panic!("renommé")
        };
        assert_eq!((renamed.display(), renamed.updated_by.as_str()), ("[ZOO] Le Zoo".to_owned(), "u2"));
        // Garder son propre nom n'est pas un doublon.
        assert!(matches!(
            update(&db, "g1", &clan.id, ("LES KRAKENS", None), "u2", at(2, 9)).await.unwrap(),
            Saved::Clan(_)
        ));
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn the_status_changes_and_the_clan_can_be_deleted_with_its_notes() {
        let (db, dir) = temp_db().await;
        let clan = krakens(&db, "g1").await;
        assert_eq!(set_status(&db, "g2", &clan.id, Status::Allie, "x", at(2, 10)).await.unwrap(), None);
        let (before, after) = set_status(&db, "g1", &clan.id, Status::Treve, "u2", at(2, 10)).await.unwrap().unwrap();
        assert_eq!((before, after.status(), after.status_changed_at), (Status::Hostile, Status::Treve, at(2, 10)));
        let (_, same) = set_status(&db, "g1", &clan.id, Status::Treve, "u3", at(3, 10)).await.unwrap().unwrap();
        assert_eq!(same.status_changed_at, at(2, 10), "même statut : rien ne change");

        let note = add_note(&db, "g1", &clan.id, "u2", "Base au D3", at(2, 11)).await.unwrap().unwrap();
        let later = add_note(&db, "g1", &clan.id, "u3", "Trêve jusqu'au wipe", at(2, 12)).await.unwrap().unwrap();
        assert_eq!(add_note(&db, "g2", &clan.id, "x", "fuite", at(2, 12)).await.unwrap(), None);
        assert_eq!(notes(&db, "g1", &clan.id).await.unwrap(), vec![later.clone(), note.clone()]);
        assert!(notes(&db, "g2", &clan.id).await.unwrap().is_empty());
        assert_eq!(delete_note(&db, "g2", &clan.id, &note.id).await.unwrap(), None);
        assert_eq!(delete_note(&db, "g1", &clan.id, &note.id).await.unwrap(), Some(note));
        assert_eq!(notes(&db, "g1", &clan.id).await.unwrap(), vec![later]);

        let clash = NewClash { at: at(1, 20), outcome: Outcome::Victoire, note: Some("3v3"), by: "u2" };
        let saved = add_clash(&db, "g1", &clan.id, clash, at(2, 13)).await.unwrap().unwrap();
        assert_eq!((saved.outcome(), saved.note.as_deref()), (Outcome::Victoire, Some("3v3")));
        let elsewhere = NewClash { at: at(1, 20), outcome: Outcome::Nul, note: None, by: "x" };
        assert_eq!(add_clash(&db, "g2", &clan.id, elsewhere, at(2, 13)).await.unwrap(), None);
        assert_eq!(manual_clashes(&db, "g1", None).await.unwrap(), vec![saved.clone()]);
        assert_eq!(delete_clash(&db, "g2", &clan.id, &saved.id).await.unwrap(), None);

        assert_eq!(delete(&db, "g2", &clan.id).await.unwrap(), None);
        assert_eq!(delete(&db, "g1", &clan.id).await.unwrap().map(|c| c.id), Some(clan.id.clone()));
        assert!(notes(&db, "g1", &clan.id).await.unwrap().is_empty(), "notes supprimées avec la fiche");
        assert!(manual_clashes(&db, "g1", None).await.unwrap().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn the_history_of_a_clan_gathers_its_entries_and_the_ops_that_name_it() {
        let (db, dir) = temp_db().await;
        let clan = krakens(&db, "g1").await;
        let new = ops::service::NewOp {
            guild: "g1",
            cycle_id: None,
            kind: ops::Kind::Defense,
            title: "Défense D3",
            size: None,
            starts_at: at(3, 20),
            by: "u1",
        };
        let op = ops::service::create(&db, new, at(3, 10)).await.unwrap();
        ops::service::close(&db, "g1", &op.id, ops::Outcome::Reussie, Some("Repoussé [KRA]"), "u1", at(3, 21))
            .await
            .unwrap();
        let clash = NewClash { at: at(1, 20), outcome: Outcome::Nul, note: None, by: "u2" };
        let manual = add_clash(&db, "g1", &clan.id, clash, at(2, 13)).await.unwrap().unwrap();

        let found = sightings(&db, "g1").await.unwrap();
        let history = super::super::history(&clan.id, &clan.name, clan.tag.as_deref(), &found);
        let sources: Vec<_> = history.iter().map(|c| c.source.clone()).collect();
        assert_eq!(sources, vec![Source::Op(op.id.clone()), Source::Manuel(manual.id)]);
        assert_eq!(history[0].result, Some(Outcome::Victoire));
        assert!(sightings(&db, "g2").await.unwrap().is_empty(), "borné au serveur");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn closed_alerts_and_ops_become_clashes_unless_nothing_happened() {
        let mut alert = Alert::sample("a1", at(2, 20));
        assert_eq!(alert_sighting(&alert), None, "alerte ouverte");
        alert.close_for_test(Some(raid::Outcome::Repousse), Some("[KRA]"), at(2, 21));
        let sighting = alert_sighting(&alert).unwrap();
        assert_eq!((sighting.result, sighting.text.as_str()), (Some(Outcome::Victoire), "[KRA]"));
        assert_eq!(sighting.title, "Raid sur la base de Alpha");
        alert.close_for_test(Some(raid::Outcome::FausseAlerte), Some("[KRA]"), at(2, 21));
        assert_eq!(alert_sighting(&alert), None);
        alert.close_for_test(Some(raid::Outcome::Raidee), None, at(2, 21));
        assert_eq!(alert_sighting(&alert), None, "sans attaquant, aucun clan à relier");

        let mut op = Op::sample("o1", ops::Kind::Raid, "Raid du soir", None, at(3, 20));
        assert_eq!(op_sighting(&op), None, "op ouverte");
        op.close_for_test(ops::Outcome::Echouee, Some("Repoussés par [KRA]"));
        let sighting = op_sighting(&op).unwrap();
        assert_eq!(sighting.result, Some(Outcome::Defaite));
        assert!(sighting.text.contains("[KRA]"), "{}", sighting.text);
        op.close_for_test(ops::Outcome::Annulee, Some("[KRA]"));
        assert_eq!(op_sighting(&op), None);
    }
}
