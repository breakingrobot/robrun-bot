//! Parcours des clans adverses communs à Discord et au site : fiche, statut,
//! notes, affrontements. Chaque écriture renvoie soit le résultat, soit un
//! message d'erreur prêt à montrer, et signale le changement au site en
//! direct ; la vérification des droits et le journal restent à l'appelant
//! (interaction ou requête).

use super::{
    Clash, Outcome, Status, Tally, clash_time, history, parse_clash_note, parse_name, parse_note, parse_tag,
    service::{self, Clan, ManualClash, NewClash, Note, Saved},
};
use crate::{context::Ctx, events::Topic, util::time::DbTime};
use anyhow::Result;
use sqlx::SqlitePool;

pub const NO_CLAN: &str = "Ce clan n'est pas (ou plus) dans la liste de ce serveur.";
pub const NO_NOTE: &str = "Cette note n'existe pas (ou plus) sur ce clan.";
pub const NO_CLASH: &str = "Cet affrontement n'existe pas (ou plus) sur ce clan.";
pub const NAME_TAKEN: &str = "Un clan de ce nom est déjà dans la liste.";
pub const TAG_TAKEN: &str = "Un clan porte déjà ce tag dans la liste.";
pub const STATUS_RESERVED: &str =
    "Seuls les Leads fixent le statut d'un clan : il est ajouté neutre, un Lead le change ensuite.";

/// Fiche complète : notes, historique et bilan.
#[derive(Clone, Debug)]
pub struct Detail {
    pub clan: Clan,
    pub notes: Vec<Note>,
    pub clashes: Vec<Clash>,
    pub tally: Tally,
}

/// Un clan dans la liste : bilan et dernier affrontement.
#[derive(Clone, Debug)]
pub struct Summary {
    pub clan: Clan,
    pub tally: Tally,
    pub last_clash: Option<DbTime>,
    pub notes: usize,
}

fn saved(saved: Saved) -> Result<Clan, String> {
    match saved {
        Saved::Clan(clan) => Ok(*clan),
        Saved::NameTaken => Err(NAME_TAKEN.to_owned()),
        Saved::TagTaken => Err(TAG_TAKEN.to_owned()),
        Saved::NotFound => Err(NO_CLAN.to_owned()),
    }
}

fn changed(ctx: &Ctx, guild: &str) {
    ctx.events.publish(guild, Topic::Clans);
}

/// Clans du serveur avec leur bilan.
pub async fn overview(db: &SqlitePool, guild: &str) -> Result<Vec<Summary>> {
    let sightings = service::sightings(db, guild).await?;
    let mut summaries = Vec::new();
    for clan in service::list(db, guild).await? {
        let clashes = history(&clan.id, &clan.name, clan.tag.as_deref(), &sightings);
        let notes = service::notes(db, guild, &clan.id).await?.len();
        summaries.push(Summary { tally: Tally::of(&clashes), last_clash: clashes.first().map(|c| c.at), notes, clan });
    }
    Ok(summaries)
}

/// Fiche d'un clan ; `None` s'il n'est pas de ce serveur.
pub async fn detail(db: &SqlitePool, guild: &str, id: &str) -> Result<Option<Detail>> {
    let Some(clan) = service::get(db, guild, id).await? else { return Ok(None) };
    let sightings = service::sightings(db, guild).await?;
    let clashes = history(&clan.id, &clan.name, clan.tag.as_deref(), &sightings);
    Ok(Some(Detail { notes: service::notes(db, guild, &clan.id).await?, tally: Tally::of(&clashes), clashes, clan }))
}

/// Ajoute un clan. Un statut autre que neutre demande `clan.statut` (`may_set_status`).
pub async fn create(
    ctx: &Ctx,
    guild: &str,
    (name, tag): (&str, &str),
    status: Status,
    by: &str,
    may_set_status: bool,
) -> Result<Result<Clan, String>> {
    if status != Status::Neutre && !may_set_status {
        return Ok(Err(STATUS_RESERVED.to_owned()));
    }
    let (name, tag) = match (parse_name(name), parse_tag(tag)) {
        (Ok(name), Ok(tag)) => (name, tag),
        (Err(message), _) | (_, Err(message)) => return Ok(Err(message)),
    };
    let clan = saved(service::create(&ctx.db, guild, (&name, tag.as_deref()), status, by, DbTime::now()).await?);
    if clan.is_ok() {
        changed(ctx, guild);
    }
    Ok(clan)
}

/// Renomme un clan ou change son tag (tag vide : retiré). Renvoie la fiche d'avant et celle d'après.
pub async fn edit(
    ctx: &Ctx,
    guild: &str,
    id: &str,
    (name, tag): (&str, &str),
    by: &str,
) -> Result<Result<(Clan, Clan), String>> {
    let Some(before) = service::get(&ctx.db, guild, id).await? else { return Ok(Err(NO_CLAN.to_owned())) };
    let (name, tag) = match (parse_name(name), parse_tag(tag)) {
        (Ok(name), Ok(tag)) => (name, tag),
        (Err(message), _) | (_, Err(message)) => return Ok(Err(message)),
    };
    let after = saved(service::update(&ctx.db, guild, id, (&name, tag.as_deref()), by, DbTime::now()).await?);
    if after.is_ok() {
        changed(ctx, guild);
    }
    Ok(after.map(|after| (before, after)))
}

/// Change le statut ; renvoie l'ancien et la fiche.
pub async fn set_status(
    ctx: &Ctx,
    guild: &str,
    id: &str,
    status: Status,
    by: &str,
) -> Result<Result<(Status, Clan), String>> {
    let Some(done) = service::set_status(&ctx.db, guild, id, status, by, DbTime::now()).await? else {
        return Ok(Err(NO_CLAN.to_owned()));
    };
    if done.0 != status {
        changed(ctx, guild);
    }
    Ok(Ok(done))
}

/// Supprime une fiche avec ses notes et ses saisies.
pub async fn delete(ctx: &Ctx, guild: &str, id: &str) -> Result<Result<Clan, String>> {
    let Some(clan) = service::delete(&ctx.db, guild, id).await? else { return Ok(Err(NO_CLAN.to_owned())) };
    changed(ctx, guild);
    Ok(Ok(clan))
}

/// Écrit une note sur un clan ; renvoie le clan et la note.
pub async fn add_note(ctx: &Ctx, guild: &str, id: &str, body: &str, by: &str) -> Result<Result<(Clan, Note), String>> {
    let Some(clan) = service::get(&ctx.db, guild, id).await? else { return Ok(Err(NO_CLAN.to_owned())) };
    let body = match parse_note(body) {
        Ok(body) => body,
        Err(message) => return Ok(Err(message)),
    };
    let Some(note) = service::add_note(&ctx.db, guild, &clan.id, by, &body, DbTime::now()).await? else {
        return Ok(Err(NO_CLAN.to_owned()));
    };
    changed(ctx, guild);
    Ok(Ok((clan, note)))
}

/// Retire une note ; renvoie le clan et la note retirée.
pub async fn delete_note(ctx: &Ctx, guild: &str, id: &str, note_id: &str) -> Result<Result<(Clan, Note), String>> {
    let Some(clan) = service::get(&ctx.db, guild, id).await? else { return Ok(Err(NO_CLAN.to_owned())) };
    let Some(note) = service::delete_note(&ctx.db, guild, &clan.id, note_id).await? else {
        return Ok(Err(NO_NOTE.to_owned()));
    };
    changed(ctx, guild);
    Ok(Ok((clan, note)))
}

/// Affrontement saisi : date et heure (JJ/MM/AAAA, HH:MM), issue, précision.
pub struct ClashInput<'a> {
    pub date: Option<&'a str>,
    pub time: Option<&'a str>,
    pub outcome: Outcome,
    pub note: Option<&'a str>,
}

/// Note un affrontement ; renvoie le clan et la saisie.
pub async fn add_clash(
    ctx: &Ctx,
    guild: &str,
    id: &str,
    input: ClashInput<'_>,
    by: &str,
) -> Result<Result<(Clan, ManualClash), String>> {
    let Some(clan) = service::get(&ctx.db, guild, id).await? else { return Ok(Err(NO_CLAN.to_owned())) };
    let now = DbTime::now();
    let (at, note) = match (clash_time(input.date, input.time, now), parse_clash_note(input.note)) {
        (Ok(at), Ok(note)) => (at, note),
        (Err(message), _) | (_, Err(message)) => return Ok(Err(message)),
    };
    let new = NewClash { at, outcome: input.outcome, note: note.as_deref(), by };
    let Some(clash) = service::add_clash(&ctx.db, guild, &clan.id, new, now).await? else {
        return Ok(Err(NO_CLAN.to_owned()));
    };
    changed(ctx, guild);
    Ok(Ok((clan, clash)))
}

/// Retire un affrontement saisi ; renvoie le clan et la saisie retirée.
pub async fn delete_clash(
    ctx: &Ctx,
    guild: &str,
    id: &str,
    clash_id: &str,
) -> Result<Result<(Clan, ManualClash), String>> {
    let Some(clan) = service::get(&ctx.db, guild, id).await? else { return Ok(Err(NO_CLAN.to_owned())) };
    let Some(clash) = service::delete_clash(&ctx.db, guild, &clan.id, clash_id).await? else {
        return Ok(Err(NO_CLASH.to_owned()));
    };
    changed(ctx, guild);
    Ok(Ok((clan, clash)))
}
