//! Base de l'encyclopédie : fiches et barème des calculateurs, amorcés à la
//! première lecture d'un serveur. Toute requête est bornée au serveur (`"guildId"`).

use super::{Bareme, Checked, Kind, format_list, parse_list, seed};
use crate::util::{
    ids::new_id,
    time::{DbDate, DbTime},
};
use anyhow::Result;
use jiff::civil::Date;
use sqlx::SqlitePool;

const FICHE_COLUMNS: &str = r#""id", "kind", "name", "price", "durationSeconds", "material", "gives", "url", "notes",
    "source", "checkedOn", "updatedById", "updatedAt""#;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Fiche {
    pub id: String,
    kind: String,
    pub name: String,
    pub price: Option<i64>,
    #[sqlx(rename = "durationSeconds")]
    pub duration_seconds: Option<i64>,
    material: String,
    pub gives: Option<String>,
    pub url: Option<String>,
    pub notes: Option<String>,
    pub source: Option<String>,
    #[sqlx(rename = "checkedOn", try_from = "DbDate")]
    pub checked_on: Date,
    #[sqlx(rename = "updatedById")]
    pub updated_by: Option<String>,
    #[sqlx(rename = "updatedAt")]
    pub updated_at: DbTime,
}

impl Fiche {
    pub fn kind(&self) -> Kind {
        Kind::from_code(&self.kind).unwrap_or(Kind::Objet)
    }

    #[cfg(test)]
    pub fn sample(kind: Kind, name: &str, price: Option<i64>, seconds: Option<i64>, material: &str) -> Self {
        Self {
            id: format!("f-{name}"),
            kind: kind.code().to_owned(),
            name: name.to_owned(),
            price,
            duration_seconds: seconds,
            material: material.to_owned(),
            gives: None,
            url: None,
            notes: None,
            source: None,
            checked_on: seed::HEISTS_CHECKED,
            updated_by: None,
            updated_at: crate::util::time::utc(2026, 11, 20, 12, 0, 0),
        }
    }

    /// Matériel d'un braquage, dans l'ordre saisi.
    pub fn material(&self) -> Vec<String> {
        self.material.lines().map(str::trim).filter(|m| !m.is_empty()).map(str::to_owned).collect()
    }
}

/// Barème enregistré, avec sa date.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BaremeRow {
    pub bareme: Bareme,
    pub checked_on: Date,
    pub updated_by: Option<String>,
    pub updated_at: DbTime,
}

#[derive(sqlx::FromRow)]
struct ConfigRow {
    #[sqlx(rename = "stolenPercent")]
    stolen_percent: String,
    #[sqlx(rename = "cargoPercent")]
    cargo_percent: String,
    #[sqlx(rename = "launderingPerHour")]
    laundering_per_hour: i64,
    decoders: String,
    fuses: String,
    #[sqlx(rename = "decoderSeconds")]
    decoder_seconds: i64,
    #[sqlx(rename = "checkedOn", try_from = "DbDate")]
    checked_on: Date,
    #[sqlx(rename = "updatedById")]
    updated_by: Option<String>,
    #[sqlx(rename = "updatedAt")]
    updated_at: DbTime,
}

impl From<ConfigRow> for BaremeRow {
    /// Une liste illisible retombe sur sa valeur de départ.
    fn from(row: ConfigRow) -> Self {
        let default = Bareme::default();
        Self {
            bareme: Bareme {
                stolen_percent: parse_list(&row.stolen_percent).unwrap_or(default.stolen_percent),
                cargo_percent: parse_list(&row.cargo_percent).unwrap_or(default.cargo_percent),
                laundering_per_hour: row.laundering_per_hour,
                decoders: parse_list(&row.decoders).unwrap_or(default.decoders),
                fuses: parse_list(&row.fuses).unwrap_or(default.fuses),
                decoder_seconds: row.decoder_seconds,
            },
            checked_on: row.checked_on,
            updated_by: row.updated_by,
            updated_at: row.updated_at,
        }
    }
}

/// Jour de Paris d'un instant (date de vérification d'une correction).
fn paris_day(at: DbTime) -> Date {
    at.paris().date()
}

/// Amorce le serveur à sa première lecture : barème de départ et fiches de
/// `seed`. Une seule fois : une fiche supprimée ensuite n'est pas recréée.
pub async fn ensure_seeded(db: &SqlitePool, guild: &str, now: DbTime) -> Result<()> {
    // Lecture d'abord : pas de transaction d'écriture à chaque consultation.
    let seeded = sqlx::query(r#"SELECT 1 FROM "EncyclopedieConfig" WHERE "guildId" = ?"#)
        .bind(guild)
        .fetch_optional(db)
        .await?
        .is_some();
    if seeded {
        return Ok(());
    }
    let mut tx = db.begin().await?;
    let created = sqlx::query(
        r#"INSERT INTO "EncyclopedieConfig" ("guildId", "checkedOn", "updatedAt", "seededAt")
           VALUES (?1, ?2, ?3, ?3) ON CONFLICT ("guildId") DO NOTHING"#,
    )
    .bind(guild)
    .bind(DbDate(seed::BAREME_CHECKED))
    .bind(now)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if created == 1 {
        for fiche in seed::FICHES {
            sqlx::query(
                r#"INSERT INTO "EncyclopedieFiche" ("id", "guildId", "kind", "name", "price", "durationSeconds",
                       "material", "source", "checkedOn", "updatedAt")
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"#,
            )
            .bind(new_id())
            .bind(guild)
            .bind(fiche.kind.code())
            .bind(fiche.name)
            .bind(fiche.price)
            .bind(fiche.duration_seconds)
            .bind(fiche.material.join("\n"))
            .bind(seed::SOURCE)
            .bind(DbDate(seed::HEISTS_CHECKED))
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Fiches du serveur, par sorte puis par nom.
pub async fn fiches(db: &SqlitePool, guild: &str) -> Result<Vec<Fiche>> {
    ensure_seeded(db, guild, DbTime::now()).await?;
    let sql = format!(
        r#"SELECT {FICHE_COLUMNS} FROM "EncyclopedieFiche" WHERE "guildId" = ?
           ORDER BY "kind", "name" COLLATE NOCASE"#
    );
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(sql)).bind(guild).fetch_all(db).await?)
}

pub async fn get(db: &SqlitePool, guild: &str, id: &str) -> Result<Option<Fiche>> {
    let sql = format!(r#"SELECT {FICHE_COLUMNS} FROM "EncyclopedieFiche" WHERE "guildId" = ? AND "id" = ?"#);
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(sql)).bind(guild).bind(id).fetch_optional(db).await?)
}

/// Résultat d'un enregistrement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saved {
    Done(Box<Fiche>),
    /// Une fiche de même sorte porte déjà ce nom.
    Duplicate,
}

fn is_duplicate(error: &sqlx::Error) -> bool {
    error.as_database_error().is_some_and(|e| e.is_unique_violation())
}

pub async fn create(db: &SqlitePool, guild: &str, fiche: &Checked, by: &str, now: DbTime) -> Result<Saved> {
    ensure_seeded(db, guild, now).await?;
    let id = new_id();
    let done = sqlx::query(
        r#"INSERT INTO "EncyclopedieFiche" ("id", "guildId", "kind", "name", "price", "durationSeconds", "material",
               "gives", "url", "notes", "source", "checkedOn", "updatedById", "updatedAt")
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)"#,
    )
    .bind(&id)
    .bind(guild)
    .bind(fiche.kind.code())
    .bind(&fiche.name)
    .bind(fiche.price)
    .bind(fiche.duration_seconds)
    .bind(fiche.material.join("\n"))
    .bind(&fiche.gives)
    .bind(&fiche.url)
    .bind(&fiche.notes)
    .bind(&fiche.source)
    .bind(DbDate(paris_day(now)))
    .bind(by)
    .bind(now)
    .execute(db)
    .await;
    match done {
        Err(error) if is_duplicate(&error) => Ok(Saved::Duplicate),
        Err(error) => Err(error.into()),
        Ok(_) => Ok(get(db, guild, &id).await?.map_or(Saved::Duplicate, |f| Saved::Done(Box::new(f)))),
    }
}

/// Corrige une fiche ; `None` si elle n'est pas de ce serveur. Elle est datée du jour.
pub async fn update(
    db: &SqlitePool,
    guild: &str,
    id: &str,
    fiche: &Checked,
    by: &str,
    now: DbTime,
) -> Result<Option<Saved>> {
    let done = sqlx::query(
        r#"UPDATE "EncyclopedieFiche" SET "kind" = ?3, "name" = ?4, "price" = ?5, "durationSeconds" = ?6,
               "material" = ?7, "gives" = ?8, "url" = ?9, "notes" = ?10, "source" = ?11, "checkedOn" = ?12,
               "updatedById" = ?13, "updatedAt" = ?14
           WHERE "guildId" = ?1 AND "id" = ?2"#,
    )
    .bind(guild)
    .bind(id)
    .bind(fiche.kind.code())
    .bind(&fiche.name)
    .bind(fiche.price)
    .bind(fiche.duration_seconds)
    .bind(fiche.material.join("\n"))
    .bind(&fiche.gives)
    .bind(&fiche.url)
    .bind(&fiche.notes)
    .bind(&fiche.source)
    .bind(DbDate(paris_day(now)))
    .bind(by)
    .bind(now)
    .execute(db)
    .await;
    match done {
        Err(error) if is_duplicate(&error) => Ok(Some(Saved::Duplicate)),
        Err(error) => Err(error.into()),
        Ok(done) if done.rows_affected() == 0 => Ok(None),
        Ok(_) => Ok(get(db, guild, id).await?.map(|f| Saved::Done(Box::new(f)))),
    }
}

/// Supprime une fiche ; renvoie celle supprimée (pour le journal).
pub async fn delete(db: &SqlitePool, guild: &str, id: &str) -> Result<Option<Fiche>> {
    let Some(fiche) = get(db, guild, id).await? else { return Ok(None) };
    sqlx::query(r#"DELETE FROM "EncyclopedieFiche" WHERE "guildId" = ? AND "id" = ?"#)
        .bind(guild)
        .bind(id)
        .execute(db)
        .await?;
    Ok(Some(fiche))
}

pub async fn bareme(db: &SqlitePool, guild: &str) -> Result<BaremeRow> {
    ensure_seeded(db, guild, DbTime::now()).await?;
    let row: ConfigRow = sqlx::query_as(
        r#"SELECT "stolenPercent", "cargoPercent", "launderingPerHour", "decoders", "fuses", "decoderSeconds",
                  "checkedOn", "updatedById", "updatedAt"
           FROM "EncyclopedieConfig" WHERE "guildId" = ?"#,
    )
    .bind(guild)
    .fetch_one(db)
    .await?;
    Ok(row.into())
}

/// Corrige le barème (vérifié avant) ; il est daté du jour.
pub async fn save_bareme(db: &SqlitePool, guild: &str, bareme: &Bareme, by: &str, now: DbTime) -> Result<BaremeRow> {
    ensure_seeded(db, guild, now).await?;
    sqlx::query(
        r#"UPDATE "EncyclopedieConfig" SET "stolenPercent" = ?2, "cargoPercent" = ?3, "launderingPerHour" = ?4,
               "decoders" = ?5, "fuses" = ?6, "decoderSeconds" = ?7, "checkedOn" = ?8, "updatedById" = ?9,
               "updatedAt" = ?10
           WHERE "guildId" = ?1"#,
    )
    .bind(guild)
    .bind(format_list(&bareme.stolen_percent))
    .bind(format_list(&bareme.cargo_percent))
    .bind(bareme.laundering_per_hour)
    .bind(format_list(&bareme.decoders))
    .bind(format_list(&bareme.fuses))
    .bind(bareme.decoder_seconds)
    .bind(DbDate(paris_day(now)))
    .bind(by)
    .bind(now)
    .execute(db)
    .await?;
    self::bareme(db, guild).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::encyclopedie::{FicheInput, check_fiche};

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("encyclopedie-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    fn at(day: i8) -> DbTime {
        crate::util::time::utc(2026, 12, day, 20, 0, 0)
    }

    fn checked(kind: Kind, name: &str) -> Checked {
        check_fiche(&FicheInput { kind: Some(kind), name: name.to_owned(), ..Default::default() }).unwrap()
    }

    #[tokio::test]
    async fn a_server_is_seeded_once_with_the_research_data_only() {
        let (db, dir) = temp_db().await;
        let list = fiches(&db, "g1").await.unwrap();
        assert_eq!(list.len(), seed::FICHES.len());
        let bank = list.iter().find(|f| f.name == "Looty Bay Bank").unwrap();
        assert_eq!((bank.kind(), bank.price, bank.duration_seconds), (Kind::Braquage, Some(424_000), Some(378)));
        assert_eq!(bank.material(), ["ID Card", "Drill", "Mini Drill"]);
        assert_eq!((bank.checked_on, bank.updated_by.as_deref()), (seed::HEISTS_CHECKED, None));
        let drill = list.iter().find(|f| f.name == "Drill").unwrap();
        assert_eq!(drill.price, None, "prix inconnu : vide");
        assert!(list.iter().all(|f| !matches!(f.kind(), Kind::Troc | Kind::Carte)));

        // Une fiche supprimée ne revient pas à la lecture suivante.
        assert!(delete(&db, "g1", &bank.id).await.unwrap().is_some());
        assert_eq!(fiches(&db, "g1").await.unwrap().len(), seed::FICHES.len() - 1);
        // Chaque serveur a sa propre copie.
        assert_eq!(fiches(&db, "g2").await.unwrap().len(), seed::FICHES.len());
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn fiches_are_created_corrected_and_dated_within_their_server() {
        let (db, dir) = temp_db().await;
        let Saved::Done(troc) = create(&db, "g1", &checked(Kind::Troc, "Gilet"), "u1", at(5)).await.unwrap() else {
            panic!("création refusée")
        };
        assert_eq!((troc.kind(), troc.updated_by.as_deref()), (Kind::Troc, Some("u1")));
        assert_eq!(troc.checked_on, jiff::civil::date(2026, 12, 5));
        assert_eq!(
            create(&db, "g1", &checked(Kind::Troc, "gilet"), "u1", at(5)).await.unwrap(),
            Saved::Duplicate,
            "même nom, même sorte"
        );
        assert!(matches!(
            create(&db, "g1", &checked(Kind::Objet, "Gilet"), "u1", at(5)).await.unwrap(),
            Saved::Done(_)
        ));

        let mut fixed = checked(Kind::Troc, "Gilet pare-balles");
        fixed.gives = Some("2 bijoux".to_owned());
        let Some(Saved::Done(after)) = update(&db, "g1", &troc.id, &fixed, "u2", at(7)).await.unwrap() else {
            panic!("correction refusée")
        };
        assert_eq!((after.gives.as_deref(), after.updated_by.as_deref()), (Some("2 bijoux"), Some("u2")));
        assert_eq!(after.checked_on, jiff::civil::date(2026, 12, 7));

        // Un autre serveur ne voit, ne corrige ni ne supprime la fiche.
        assert_eq!(get(&db, "g2", &troc.id).await.unwrap(), None);
        assert_eq!(update(&db, "g2", &troc.id, &fixed, "u9", at(7)).await.unwrap(), None);
        assert_eq!(delete(&db, "g2", &troc.id).await.unwrap(), None);
        assert!(get(&db, "g1", &troc.id).await.unwrap().is_some());
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn the_scale_starts_from_the_research_values_and_is_corrected_per_server() {
        let (db, dir) = temp_db().await;
        let start = bareme(&db, "g1").await.unwrap();
        assert_eq!((start.bareme, start.checked_on, start.updated_by), (Bareme::default(), seed::BAREME_CHECKED, None));
        let new =
            Bareme { laundering_per_hour: 200_000, stolen_percent: [100, 110, 125, 140, 160], ..Bareme::default() };
        let saved = save_bareme(&db, "g1", &new, "u1", at(6)).await.unwrap();
        assert_eq!((saved.bareme, saved.updated_by.as_deref()), (new, Some("u1")));
        assert_eq!(saved.checked_on, jiff::civil::date(2026, 12, 6));
        assert_eq!(bareme(&db, "g2").await.unwrap().bareme, Bareme::default());
        std::fs::remove_dir_all(dir).ok();
    }
}
