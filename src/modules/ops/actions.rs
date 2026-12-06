//! Parcours des ops communs à Discord et au site : lecture du formulaire,
//! création, réponse, clôture, absences. Chaque parcours renvoie soit le
//! résultat, soit un message d'erreur prêt à montrer ; la vérification des
//! droits et le journal restent à l'appelant (interaction ou requête).

use super::{
    Kind, Outcome, Publication, Status, check_size, publish,
    service::{self, Absence, NewOp, Op, Responded},
};
use crate::{
    context::Ctx,
    modules::cycle::{normalize_server_id, service::Cycle},
    util::time::{DbTime, days, parse_event_date},
};
use anyhow::Result;
use jiff::{SignedDuration, civil::Date};

/// Titre d'op : 60 caractères au plus.
pub const TITLE_MAX: usize = 60;
/// Précision de clôture : 200 caractères au plus.
pub const NOTE_MAX: usize = 200;
/// Motif d'absence : 100 caractères au plus.
pub const REASON_MAX: usize = 100;
/// Une op se prévoit au plus 30 jours à l'avance…
const AHEAD_DAYS: i64 = 30;
/// … et au plus tard 1 heure après son début (défense déjà commencée).
const LATE_MINUTES: i64 = 60;

/// Ce qui a été saisi pour créer une op.
#[derive(Clone, Debug, Default)]
pub struct OpForm {
    pub kind: Option<Kind>,
    pub title: Option<String>,
    /// `JJ/MM/AAAA` ; vide : aujourd'hui (heure de Paris).
    pub date: Option<String>,
    /// `HH:MM`, heure de Paris ; pour un conflit, heure du combat.
    pub time: String,
    pub size: Option<i64>,
    /// Cycle visé (identifiant ou serveur de jeu) quand plusieurs sont en cours.
    pub cycle: Option<String>,
}

/// Op prête à enregistrer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parsed {
    pub kind: Kind,
    pub title: String,
    pub starts_at: DbTime,
    pub size: Option<u8>,
    pub cycle_id: Option<String>,
}

fn optional(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|v| !v.is_empty())
}

/// Lit et vérifie le formulaire. `cycles` : cycles en cours du serveur.
pub fn parse_form(form: &OpForm, cycles: &[Cycle], now: DbTime) -> Result<Parsed, String> {
    let kind = form.kind.ok_or("Choisis le type d'op.")?;
    let today = now.paris().strftime("%d/%m/%Y").to_string();
    let date = optional(&form.date).unwrap_or(&today);
    let starts_at = parse_event_date(date, &form.time).ok_or(
        "Date ou heure illisible : date `JJ/MM/AAAA` et heure `HH:MM`, heure de Paris (ex. 12/12/2026 et 21:00).",
    )?;
    if starts_at.0 < now.0 - SignedDuration::from_mins(LATE_MINUTES) {
        return Err("Cette heure est déjà passée : vérifie la date.".to_owned());
    }
    if starts_at.0 > now.0 + days(AHEAD_DAYS) {
        return Err(format!("Une op se prévoit au plus {AHEAD_DAYS} jours à l'avance."));
    }
    let size = check_size(kind, form.size)?;
    let title = optional(&form.title).map_or_else(|| kind.label().to_owned(), |t| t.chars().take(TITLE_MAX).collect());
    let cycle_id = match optional(&form.cycle) {
        Some(raw) => {
            let server = normalize_server_id(raw);
            let found = cycles.iter().find(|c| c.id == raw || server.as_deref() == Some(c.server_id.as_str()));
            Some(found.ok_or("Ce serveur de jeu n'est pas suivi : choisis-le dans la liste proposée.")?.id.clone())
        }
        None => match cycles {
            [] => None,
            [only] => Some(only.id.clone()),
            _ => {
                // Même texte sur Discord (option `serveur`) et sur le site (liste « Serveur de jeu »).
                return Err("Plusieurs serveurs de jeu sont en cours : précise celui de l'op.".to_owned());
            }
        },
    };
    Ok(Parsed { kind, title, starts_at, size, cycle_id })
}

/// Résultat d'une création : l'op, et le sort de sa publication sur Discord.
pub struct Created {
    pub op: Op,
    pub published: Publication,
}

/// Crée l'op, la publie dans le salon des ops et rafraîchit le panneau.
pub async fn create(ctx: &Ctx, guild: &str, form: &OpForm, by: &str) -> Result<Result<Created, String>> {
    let now = DbTime::now();
    let cycles = crate::modules::cycle::service::active(&ctx.db, guild).await?;
    let parsed = match parse_form(form, &cycles, now) {
        Ok(parsed) => parsed,
        Err(message) => return Ok(Err(message)),
    };
    let new = NewOp {
        guild,
        cycle_id: parsed.cycle_id.as_deref(),
        kind: parsed.kind,
        title: &parsed.title,
        size: parsed.size,
        starts_at: parsed.starts_at,
        by,
    };
    let op = service::create(&ctx.db, new, now).await?;
    let published = match publish::publish_new(ctx, &op).await {
        Ok(published) => published,
        Err(error) => {
            tracing::warn!(%guild, op_id = %op.id, ?error, "op : publication impossible");
            Publication::Failed
        }
    };
    publish::refresh(ctx, guild, &op.id).await;
    let op = service::get(&ctx.db, guild, &op.id).await?.unwrap_or(op);
    Ok(Ok(Created { op, published }))
}

pub const NO_OP: &str = "Cette op n'existe pas (ou plus) sur ce serveur.";
pub const CLOSED: &str = "Cette op est close : les réponses sont fermées.";

/// Enregistre la réponse d'un membre (droits et appartenance vérifiés avant).
pub async fn respond(ctx: &Ctx, guild: &str, op_id: &str, user: &str, status: Status) -> Result<Result<Op, String>> {
    match service::respond(&ctx.db, guild, op_id, user, status, DbTime::now()).await? {
        Responded::NoOp => return Ok(Err(NO_OP.to_owned())),
        Responded::Closed => return Ok(Err(CLOSED.to_owned())),
        Responded::Saved => {}
    }
    publish::refresh(ctx, guild, op_id).await;
    Ok(service::get(&ctx.db, guild, op_id).await?.ok_or_else(|| NO_OP.to_owned()))
}

/// Clôt (ou annule) une op : son vocal disparaît, son message perd ses boutons.
pub async fn close(
    ctx: &Ctx,
    guild: &str,
    op_id: &str,
    outcome: Outcome,
    note: Option<&str>,
    by: &str,
) -> Result<Result<Op, String>> {
    let note = note.map(str::trim).filter(|n| !n.is_empty()).map(|n| n.chars().take(NOTE_MAX).collect::<String>());
    let Some(op) = service::close(&ctx.db, guild, op_id, outcome, note.as_deref(), by, DbTime::now()).await? else {
        return Ok(Err(match service::get(&ctx.db, guild, op_id).await? {
            Some(_) => "Cette op est déjà close.".to_owned(),
            None => NO_OP.to_owned(),
        }));
    };
    if let Some(voice) = &op.voice_channel_id
        && publish::drop_voice(ctx, voice).await
    {
        service::set_voice(&ctx.db, guild, op_id, None, DbTime::now()).await?;
    }
    publish::refresh(ctx, guild, op_id).await;
    // Assiduité et résultats du clan : le panneau des classements suit.
    crate::modules::stats::panel::request(guild);
    Ok(Ok(service::get(&ctx.db, guild, op_id).await?.unwrap_or(op)))
}

/// Lit un jour `JJ/MM/AAAA`.
pub fn parse_day(raw: &str) -> Option<Date> {
    Date::strptime("%d/%m/%Y", raw.trim()).ok().filter(|day| crate::util::time::plausible_day(*day))
}

/// Déclare une absence (`au` vide : un seul jour) et met à jour les ops touchées.
pub async fn add_absence(
    ctx: &Ctx,
    guild: &str,
    user: &str,
    from: &str,
    until: Option<&str>,
    reason: Option<&str>,
) -> Result<Result<(Absence, u64), String>> {
    const FORMAT: &str = "Date illisible : écris-la `JJ/MM/AAAA` (ex. 24/12/2026).";
    let Some(starts_on) = parse_day(from) else { return Ok(Err(FORMAT.to_owned())) };
    let ends_on = match until.map(str::trim).filter(|u| !u.is_empty()) {
        Some(raw) => match parse_day(raw) {
            Some(day) => day,
            None => return Ok(Err(FORMAT.to_owned())),
        },
        None => starts_on,
    };
    let now = DbTime::now();
    if let Err(message) = service::check_absence(starts_on, ends_on, service::paris_day(now)) {
        return Ok(Err(message));
    }
    let reason =
        reason.map(str::trim).filter(|r| !r.is_empty()).map(|r| r.chars().take(REASON_MAX).collect::<String>());
    let added = service::add_absence(&ctx.db, guild, user, starts_on, ends_on, reason.as_deref(), now).await?;
    if added.1 > 0 {
        publish::refresh_all(ctx, guild).await;
    } else {
        ctx.events.publish(guild, crate::events::Topic::Ops);
    }
    Ok(Ok(added))
}

/// Retire une absence du membre ; `false` si elle n'est pas à lui.
pub async fn remove_absence(ctx: &Ctx, guild: &str, user: &str, id: &str) -> Result<bool> {
    let removed = service::remove_absence(&ctx.db, guild, user, id).await?;
    if removed {
        publish::refresh_all(ctx, guild).await;
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::cycle::service::WipeSource;

    fn utc(day: i8, hour: i8) -> DbTime {
        crate::util::time::utc(2026, 12, day, hour, 0, 0)
    }

    fn form(kind: Kind, date: Option<&str>, time: &str) -> OpForm {
        OpForm { kind: Some(kind), date: date.map(str::to_owned), time: time.to_owned(), ..OpForm::default() }
    }

    fn cycle(server: &str) -> Cycle {
        Cycle::sample(server, WipeSource::Computed, utc(1, 17), utc(8, 17))
    }

    #[test]
    fn the_form_reads_paris_time_and_defaults_to_today() {
        // 5 décembre, 10 h UTC = 11 h à Paris.
        let parsed = parse_form(&form(Kind::Commerce, None, "17:30"), &[], utc(5, 10)).unwrap();
        assert_eq!(parsed.starts_at, crate::util::time::utc(2026, 12, 5, 16, 30, 0));
        assert_eq!((parsed.kind, parsed.title.as_str(), parsed.size), (Kind::Commerce, "Conflit de commerce", Some(3)));
        assert_eq!(parsed.cycle_id, None);

        let mut named = form(Kind::Raid, Some("06/12/2026"), "21h00");
        named.title = Some("  Base des Rouges  ".to_owned());
        named.size = Some(9);
        let parsed = parse_form(&named, &[], utc(5, 10)).unwrap();
        assert_eq!((parsed.title.as_str(), parsed.size), ("Base des Rouges", Some(9)));
    }

    #[test]
    fn the_form_refuses_what_makes_no_sense() {
        let now = utc(5, 10);
        let refuse = |form: OpForm| parse_form(&form, &[], now).unwrap_err();
        assert!(refuse(OpForm { time: "21:00".to_owned(), ..OpForm::default() }).contains("type d'op"));
        assert!(refuse(form(Kind::Raid, Some("31/02/2026"), "21:00")).contains("illisible"));
        assert!(refuse(form(Kind::Raid, Some("05/12/2026"), "08:00")).contains("déjà passée"));
        assert!(refuse(form(Kind::Raid, Some("05/02/2027"), "21:00")).contains("30 jours"));
        let mut wrong_size = form(Kind::Commerce, None, "21:00");
        wrong_size.size = Some(4);
        assert!(refuse(wrong_size).contains("3v3, 6v6, 12v12"));
        // Une défense commencée il y a moins d'une heure passe.
        assert!(parse_form(&form(Kind::Defense, None, "10:30"), &[], now).is_ok());
    }

    #[test]
    fn the_op_follows_the_cycle_in_progress() {
        let now = utc(5, 10);
        let (one, two) = (cycle("EU-0 1810"), cycle("EU-0 2000"));
        let parsed = parse_form(&form(Kind::Raid, None, "21:00"), std::slice::from_ref(&one), now).unwrap();
        assert_eq!(parsed.cycle_id.as_deref(), Some(one.id.as_str()));
        let both = [one, two.clone()];
        assert!(parse_form(&form(Kind::Raid, None, "21:00"), &both, now).unwrap_err().contains("Plusieurs"));
        let mut chosen = form(Kind::Raid, None, "21:00");
        chosen.cycle = Some("eu-02000".to_owned());
        assert_eq!(parse_form(&chosen, &both, now).unwrap().cycle_id.as_deref(), Some(two.id.as_str()));
        chosen.cycle = Some("EU-0 9999".to_owned());
        assert!(parse_form(&chosen, &both, now).unwrap_err().contains("pas suivi"));
    }

    #[test]
    fn days_are_typed_the_french_way() {
        assert_eq!(parse_day(" 24/12/2026 "), Some(jiff::civil::date(2026, 12, 24)));
        assert_eq!(parse_day("2026-12-24"), None);
        // Année hors du plausible : faute de frappe, et le lendemain du 31/12/9999 n'existe pas.
        assert_eq!(parse_day("31/12/9999"), None);
        assert_eq!(parse_day("01/01/0001"), None);
    }
}
