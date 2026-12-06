//! Dates en base et fuseau horaire.
//!
//! Le conteneur de prod tourne en UTC : sans conversion explicite, une saisie
//! « 21:00 » serait enregistrée à 21:00 UTC (23:00 heure française). Toutes les
//! saisies sont donc interprétées en Europe/Paris, heure d'été comprise.

use jiff::{
    SignedDuration, Timestamp, ZonedDateTime,
    civil::{Date, DateTime, Time},
    tz::TimeZone,
};
use sqlx::{
    Database, Decode, Encode, Sqlite, Type, TypeInfo, ValueRef,
    encode::IsNull,
    error::BoxDynError,
    sqlite::{SqliteTypeInfo, SqliteValueRef},
};
use std::sync::LazyLock;

/// Fuseau de Paris, tiré de la base de fuseaux embarquée dans le binaire
/// (l'image Docker n'a pas de `/usr/share/zoneinfo`).
pub static TIMEZONE: LazyLock<TimeZone> =
    LazyLock::new(|| TimeZone::get("Europe/Paris").expect("Europe/Paris figure dans la base de fuseaux embarquée"));

/// Durée de `n` jours de 24 heures exactement (pas de jours civils).
pub const fn days(n: i64) -> SignedDuration {
    SignedDuration::from_hours(n * 24)
}

/// Nombre de jours de 24 heures entiers d'une durée, arrondi vers zéro.
pub const fn whole_days(span: SignedDuration) -> i64 {
    span.as_secs() / 86_400
}

/// Instant UTC stocké en texte ISO 8601 (`2026-08-10T21:00:00.000Z`), le format
/// de l'ancienne version Prisma. Ce format se trie comme une chaîne : les
/// comparaisons SQL restent de simples comparaisons de texte, indexables.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DbTime(pub Timestamp);

impl DbTime {
    pub fn now() -> Self {
        Self(Timestamp::now())
    }

    pub fn unix(self) -> i64 {
        self.0.as_second()
    }

    /// L'instant en heure de Paris.
    pub fn paris(self) -> ZonedDateTime {
        self.0.to_zoned_datetime(TIMEZONE.clone())
    }

    pub fn to_db_string(self) -> String {
        self.0.strftime("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
    }

    fn parse(raw: &str) -> Option<Self> {
        if let Ok(parsed) = raw.parse::<Timestamp>() {
            return Some(Self(parsed));
        }
        // Valeurs par défaut SQLite (CURRENT_TIMESTAMP) : « 2026-08-10 21:00:00 ».
        // `%.f` accepte les fractions de seconde comme leur absence.
        ["%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S%.f"]
            .iter()
            .find_map(|format| DateTime::strptime(format, raw).ok())
            .and_then(|naive| TimeZone::UTC.to_timestamp(naive).ok())
            .map(Self)
    }
}

impl From<Timestamp> for DbTime {
    fn from(value: Timestamp) -> Self {
        Self(value)
    }
}

impl Type<Sqlite> for DbTime {
    fn type_info() -> SqliteTypeInfo {
        <String as Type<Sqlite>>::type_info()
    }

    fn compatible(ty: &SqliteTypeInfo) -> bool {
        matches!(ty.name(), "TEXT" | "DATETIME" | "INTEGER" | "NULL")
    }
}

impl Encode<'_, Sqlite> for DbTime {
    fn encode_by_ref(&self, buf: &mut <Sqlite as Database>::ArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <String as Encode<Sqlite>>::encode(self.to_db_string(), buf)
    }
}

impl<'r> Decode<'r, Sqlite> for DbTime {
    fn decode(value: SqliteValueRef<'r>) -> Result<Self, BoxDynError> {
        if value.type_info().name() == "INTEGER" {
            let millis = <i64 as Decode<Sqlite>>::decode(value)?;
            return Timestamp::from_millisecond(millis)
                .map(Self)
                .map_err(|_| format!("timestamp invalide : {millis}").into());
        }
        let raw = <&str as Decode<Sqlite>>::decode(value)?;
        Self::parse(raw).ok_or_else(|| format!("date invalide en base : {raw}").into())
    }
}

/// Jour sans heure stocké en texte `AAAA-MM-JJ` (absences, jours de stats).
/// Sert à lire les colonnes : `#[sqlx(try_from = "DbDate")]` sur un champ `Date`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DbDate(pub Date);

impl From<DbDate> for Date {
    fn from(value: DbDate) -> Self {
        value.0
    }
}

impl Type<Sqlite> for DbDate {
    fn type_info() -> SqliteTypeInfo {
        <String as Type<Sqlite>>::type_info()
    }

    fn compatible(ty: &SqliteTypeInfo) -> bool {
        matches!(ty.name(), "TEXT" | "DATE" | "NULL")
    }
}

impl Encode<'_, Sqlite> for DbDate {
    fn encode_by_ref(&self, buf: &mut <Sqlite as Database>::ArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <String as Encode<Sqlite>>::encode(self.0.to_string(), buf)
    }
}

impl<'r> Decode<'r, Sqlite> for DbDate {
    fn decode(value: SqliteValueRef<'r>) -> Result<Self, BoxDynError> {
        let raw = <&str as Decode<Sqlite>>::decode(value)?;
        Date::strptime("%Y-%m-%d", raw).map(Self).map_err(|_| format!("jour invalide en base : {raw}").into())
    }
}

static DATE_PATTERN: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^(\d{1,2})/(\d{1,2})/(\d{4})$").expect("regex valide"));
static TIME_PATTERN: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^(\d{1,2})[:hH](\d{2})$").expect("regex valide"));

/// Date lisible en heure de Paris, là où les timestamps Discord ne sont pas
/// rendus (libellés d'autocomplétion, titres).
pub fn format_date_label(date: DbTime) -> String {
    date.paris().strftime("%d/%m/%Y %H:%M").to_string()
}

/// Convertit une heure locale de Paris en instant UTC. Lors du passage à
/// l'heure d'été, une heure inexistante (02:30) est décalée d'une heure ; lors
/// du retour à l'heure d'hiver, la première occurrence est retenue.
fn paris_to_utc(naive: DateTime) -> Option<Timestamp> {
    TIMEZONE.to_ambiguous_timestamp(naive).compatible().ok()
}

/// Années acceptées dans une saisie : au-delà, c'est une faute de frappe, et
/// l'arithmétique des dates (wipe = ouverture + 7 jours, lendemain d'une
/// absence) sortirait des bornes du calendrier.
pub const YEARS: std::ops::RangeInclusive<i16> = 2000..=2100;

/// Jour d'une année plausible ([`YEARS`]).
pub fn plausible_day(day: Date) -> bool {
    YEARS.contains(&day.year())
}

/// Instant d'une année plausible ([`YEARS`], en UTC).
pub fn plausible_instant(instant: Timestamp) -> bool {
    // 01/01/2000 et 01/01/2101 à minuit UTC, en secondes Unix.
    (946_684_800..4_133_980_800).contains(&instant.as_second())
}

/// Convertit une saisie JJ/MM/AAAA + HH:MM (heure de Paris) en instant UTC.
/// Renvoie `None` si le format ou la date sont invalides (ex : 31/02).
pub fn parse_event_date(date_label: &str, time_label: &str) -> Option<DbTime> {
    let date = DATE_PATTERN.captures(date_label.trim())?;
    let time = TIME_PATTERN.captures(time_label.trim())?;
    let day: i8 = date[1].parse().ok()?;
    let month: i8 = date[2].parse().ok()?;
    let year: i16 = date[3].parse().ok()?;
    let hours: i8 = time[1].parse().ok()?;
    let minutes: i8 = time[2].parse().ok()?;

    let date = Date::new(year, month, day).ok().filter(|date| plausible_day(*date))?;
    let time = Time::new(hours, minutes, 0, 0).ok()?;
    paris_to_utc(date.to_datetime(time)).map(DbTime)
}

/// Minuit heure de Paris du jour `day`, exprimé en UTC.
pub fn paris_day_start(day: Date) -> DbTime {
    DbTime(paris_to_utc(day.to_datetime(Time::midnight())).expect("minuit existe toujours à Paris"))
}

/// Instant UTC à partir de ses composantes, pour les tests.
#[cfg(test)]
pub fn utc(year: i16, month: i8, day: i8, hour: i8, minute: i8, second: i8) -> DbTime {
    let civil = Date::new(year, month, day).unwrap().to_datetime(Time::new(hour, minute, second, 0).unwrap());
    DbTime(TimeZone::UTC.to_timestamp(civil).unwrap())
}

/// Instant à partir d'une heure locale de Paris, pour les tests.
#[cfg(test)]
pub fn paris(year: i16, month: i8, day: i8, hour: i8, minute: i8, second: i8) -> DbTime {
    let civil = Date::new(year, month, day).unwrap().to_datetime(Time::new(hour, minute, second, 0).unwrap());
    DbTime(paris_to_utc(civil).unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_paris_time_with_dst() {
        // Été : UTC+2.
        let summer = parse_event_date("15/07/2026", "21:00").unwrap();
        assert_eq!(summer.to_db_string(), "2026-07-15T19:00:00.000Z");
        // Hiver : UTC+1.
        let winter = parse_event_date("15/01/2026", "21h00").unwrap();
        assert_eq!(winter.to_db_string(), "2026-01-15T20:00:00.000Z");
    }

    #[test]
    fn rejects_overflowing_dates() {
        assert!(parse_event_date("31/02/2026", "21:00").is_none());
        // Année hors du plausible : refusée, plutôt qu'un calcul de date hors du calendrier plus loin.
        assert!(parse_event_date("25/12/9999", "18:00").is_none());
        assert!(parse_event_date("01/01/1999", "18:00").is_none());
        assert!(plausible_instant("2100-12-31T23:59:59Z".parse().unwrap()));
        assert!(!plausible_instant("9999-12-30T00:00:00Z".parse().unwrap()));
        assert!(!plausible_instant("1999-12-31T23:59:59Z".parse().unwrap()));
        assert!(parse_event_date("10/13/2026", "21:00").is_none());
        assert!(parse_event_date("10/10/2026", "24:00").is_none());
        assert!(parse_event_date("10-10-2026", "21:00").is_none());
    }

    #[test]
    fn a_paris_day_starts_at_local_midnight() {
        let day = Date::new(2026, 10, 25).unwrap();
        // Jour du passage à l'heure d'hiver : minuit est encore en UTC+2.
        assert_eq!(paris_day_start(day).to_db_string(), "2026-10-24T22:00:00.000Z");
        assert_eq!(paris_day_start(day.tomorrow().unwrap()).to_db_string(), "2026-10-25T23:00:00.000Z");
    }

    #[test]
    fn parses_legacy_formats() {
        assert!(DbTime::parse("2026-08-10T02:04:20.123Z").is_some());
        assert!(DbTime::parse("2026-08-10 02:04:20").is_some());
        let stored = |raw: &str| DbTime::parse(raw).map(DbTime::to_db_string);
        assert_eq!(stored("2026-08-10 21:00:00").as_deref(), Some("2026-08-10T21:00:00.000Z"));
        assert_eq!(stored("2026-08-10 21:00:00.5").as_deref(), Some("2026-08-10T21:00:00.500Z"));
        assert_eq!(stored("2026-08-10T21:00:00.123").as_deref(), Some("2026-08-10T21:00:00.123Z"));
        assert_eq!(stored("2026-08-10T23:00:00+02:00").as_deref(), Some("2026-08-10T21:00:00.000Z"));
        assert_eq!(stored("10/08/2026 21:00"), None);
    }

    #[test]
    fn stored_instants_keep_milliseconds_only() {
        let at = DbTime(Timestamp::new(1_786_395_600, 123_987_654).unwrap());
        assert_eq!(at.to_db_string(), "2026-08-10T21:00:00.123Z");
        assert_eq!(at.unix(), 1_786_395_600);
    }

    #[test]
    fn paris_gaps_move_forward_and_folds_take_the_first_time() {
        // 29 mars 2026 : 02:30 n'existe pas, l'heure est décalée à 03:30 (UTC+2).
        assert_eq!(parse_event_date("29/03/2026", "02:30").unwrap().to_db_string(), "2026-03-29T01:30:00.000Z");
        // 25 octobre 2026 : 02:30 existe deux fois, la première (UTC+2) est retenue.
        assert_eq!(parse_event_date("25/10/2026", "02:30").unwrap().to_db_string(), "2026-10-25T00:30:00.000Z");
        assert_eq!(format_date_label(utc(2026, 10, 25, 1, 30, 0)), "25/10/2026 02:30");
        assert_eq!(format_date_label(utc(2026, 7, 15, 19, 0, 0)), "15/07/2026 21:00");
    }

    #[tokio::test]
    async fn columns_decode_text_and_integer_values() {
        let db = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        let (text, millis, day): (DbTime, DbTime, DbDate) =
            sqlx::query_as("SELECT '2026-08-10 21:00:00', 1786395600123, '2026-12-24'").fetch_one(&db).await.unwrap();
        assert_eq!(text.to_db_string(), "2026-08-10T21:00:00.000Z");
        assert_eq!(millis.to_db_string(), "2026-08-10T21:00:00.123Z");
        assert_eq!(Date::from(day), Date::new(2026, 12, 24).unwrap());
        let (stored, day): (String, String) =
            sqlx::query_as("SELECT ?, ?").bind(text).bind(day).fetch_one(&db).await.unwrap();
        assert_eq!((stored.as_str(), day.as_str()), ("2026-08-10T21:00:00.000Z", "2026-12-24"));
        assert!(sqlx::query_as::<_, (DbDate,)>("SELECT '24/12/2026'").fetch_one(&db).await.is_err());
        db.close().await;
    }
}
