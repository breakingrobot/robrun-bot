//! Tâche de chaque minute : rappels de wipe dus (salon d'annonce, puis
//! notifications personnelles), clôture des cycles passés au
//! wipe avec leur bilan, et panneaux « Serveur du clan » tenus à jour.

use super::{config, notice, panel, service, summary};
use crate::{
    context::{Context, Ctx},
    discord::messages::{self, Mentions, Outgoing, parse_id},
    modules::notifications,
    util::time::DbTime,
};
use anyhow::{Context as _, Result};
use sqlx::SqlitePool;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::time::Duration;

const INTERVAL: Duration = Duration::from_secs(60);

/// Publication d'un message dans un salon (Discord en vrai, un relevé en test).
trait Announcer {
    async fn post(&self, channel_id: &str, message: Outgoing) -> Result<()>;

    /// Rappel personnel aux membres du clan, selon leurs notifications ; la
    /// mention tombe dans `channel_id` (salon d'annonce).
    async fn notify(&self, guild: &str, text: &str, channel_id: Option<&str>) -> Result<()>;
    /// Membres actuels du clan : seuls eux reçoivent une distinction.
    async fn clan(&self, guild: &str) -> Result<HashSet<String>>;
}

struct Discord<'a>(&'a Ctx);

impl Announcer for Discord<'_> {
    async fn post(&self, channel_id: &str, message: Outgoing) -> Result<()> {
        let channel_id = parse_id(channel_id).context("salon d'annonce du cycle invalide")?;
        messages::send(self.0, channel_id, &message).await?;
        Ok(())
    }

    async fn notify(&self, guild: &str, text: &str, channel_id: Option<&str>) -> Result<()> {
        let guild_id = parse_id(guild).context("serveur du cycle invalide")?;
        let members = notifications::send::clan_members(self.0, guild_id).await?;
        let call = |users: &[String]| notifications::send::mention_line(users, "rappel du wipe ci-dessus.");
        let notice = notifications::send::Notice {
            dm: Outgoing::text(text),
            channel: channel_id.and_then(parse_id),
            mention: &call,
        };
        notifications::send::deliver(self.0, guild, notifications::Kind::CycleReminder, &members, &notice).await?;
        Ok(())
    }

    async fn clan(&self, guild: &str) -> Result<HashSet<String>> {
        let guild_id = parse_id(guild).context("serveur invalide")?;
        crate::modules::stats::service::clan_of(self.0, guild_id).await
    }
}

/// Ce qu'a fait un passage.
#[derive(Debug, Default, PartialEq, Eq)]
struct Report {
    /// Serveurs Discord dont un cycle a changé (rappel noté, cycle clos).
    guilds: BTreeSet<String>,
    /// Cycles clos à ce passage.
    closed: Vec<String>,
}

/// Envoie les rappels dus puis clôt les cycles passés au wipe. Une erreur sur
/// un cycle n'empêche pas de traiter les autres.
async fn tick(db: &SqlitePool, now: DbTime, out: &impl Announcer) -> Result<Report> {
    let mut report = Report::default();
    for due in service::due_reminders(db, now).await? {
        match remind(db, now, out, &due).await {
            Ok(()) => {
                report.guilds.insert(due.guild_id.clone());
            }
            Err(error) => {
                tracing::warn!(guild = %due.guild_id, cycle = %due.cycle.id, ?error, "rappel de wipe non envoyé")
            }
        }
    }
    for (guild, cycle) in service::wiped(db, now).await? {
        match close(db, now, out, &guild, &cycle).await {
            Ok(true) => {
                report.closed.push(cycle.id.clone());
                report.guilds.insert(guild);
            }
            Ok(false) => {}
            Err(error) => tracing::error!(%guild, cycle = %cycle.id, ?error, "clôture du cycle au wipe"),
        }
    }
    Ok(report)
}

/// Poste un rappel dans le salon d'annonce, puis le note. Sans salon réglé,
/// le rappel est noté sans être envoyé ; un envoi refusé sera retenté.
async fn remind(db: &SqlitePool, now: DbTime, out: &impl Announcer, due: &service::DueReminder) -> Result<()> {
    let settings = config::get(db, &due.guild_id).await?;
    if let Some(channel) = &settings.announce_channel_id {
        let role = settings.announce_role_id.as_deref();
        let roles = role.and_then(parse_id).into_iter().collect();
        let message = Outgoing::text(notice::reminder(&due.cycle, due.reminder, now, role))
            .with_mentions(Mentions::Explicit { users: Vec::new(), roles, everyone: false });
        out.post(channel, message).await?;
    }
    // Rappel personnel (message privé ou mention, selon chacun) : un échec est tracé, pas retenté.
    let text = notice::reminder(&due.cycle, due.reminder, now, None);
    if let Err(error) = out.notify(&due.guild_id, &text, settings.announce_channel_id.as_deref()).await {
        tracing::warn!(guild = %due.guild_id, cycle = %due.cycle.id, ?error, "rappel de wipe personnel non envoyé");
    }
    service::mark_reminded(db, &due.guild_id, &due.cycle.id, due.reminder, now).await
}

/// Clôt un cycle passé au wipe. Seul le passage qui le clôt publie le bilan,
/// et garde les objectifs (le vote se vide avec le dernier cycle ouvert).
async fn close(
    db: &SqlitePool,
    now: DbTime,
    out: &impl Announcer,
    guild: &str,
    cycle: &service::Cycle,
) -> Result<bool> {
    if !service::close(db, guild, &cycle.id, now).await? {
        return Ok(false);
    }
    // Sans liste du clan lisible, le bilan part quand même, sans distinction.
    let clan = out.clan(guild).await.unwrap_or_else(|error| {
        tracing::warn!(%guild, ?error, "membres du clan illisibles : bilan sans distinction");
        HashSet::new()
    });
    let bilan = summary::build(db, guild, cycle, &clan, now).await?;
    summary::archive_goals(db, guild, &cycle.id, &bilan.goals, now).await?;
    if let Some(channel) = config::get(db, guild).await?.announce_channel_id {
        // Le bilan ne part qu'une fois : un envoi refusé est tracé, pas retenté.
        if let Err(error) = out.post(&channel, Outgoing::components_v2(notice::summary(&bilan))).await {
            tracing::warn!(%guild, cycle = %cycle.id, ?error, "bilan du cycle non publié");
        }
    }
    tracing::info!(%guild, cycle = %cycle.id, server = %cycle.server_id, "cycle clos avec son bilan");
    Ok(true)
}

/// Clôture demandée par le staff (`/cycle clore`) : avec bilan, comme au wipe
/// (bilan publié, objectifs gardés, vote vidé) ; sans bilan, le cycle est
/// seulement clos. `false` s'il l'était déjà.
pub async fn close_now(
    ctx: &Ctx,
    guild: &str,
    cycle: &service::Cycle,
    now: DbTime,
    with_summary: bool,
) -> Result<bool> {
    if with_summary {
        close(&ctx.db, now, &Discord(ctx), guild, cycle).await
    } else {
        service::close(&ctx.db, guild, &cycle.id, now).await
    }
}

/// Lance la tâche de chaque minute.
pub fn spawn(ctx: Context) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        // Dernier rendu publié par panneau : un panneau inchangé n'est pas réédité.
        let mut seen: HashMap<String, String> = HashMap::new();
        loop {
            ticker.tick().await;
            match tick(&ctx.db, DbTime::now(), &Discord(&ctx)).await {
                Ok(report) => {
                    for guild in &report.guilds {
                        ctx.events.publish(guild, crate::events::Topic::Cycles);
                        // Ouverture ou clôture : équipes et « Qui est en jeu » suivent ;
                        // le panneau du cycle est resynchronisé juste après.
                        crate::modules::equipes::panel::refresh(&ctx, guild).await;
                        crate::modules::steam::changed(&ctx, guild).await;
                        // Wipe : le panneau des classements rappelle les distinctions du cycle clos.
                        crate::modules::stats::panel::refresh(&ctx, guild).await;
                    }
                }
                Err(error) => tracing::error!(?error, "tâche du cycle"),
            }
            match config::guilds_with_panel(&ctx.db).await {
                Ok(guilds) => {
                    for guild in guilds {
                        if let Err(error) = panel::sync(&ctx, &guild, &mut seen).await {
                            tracing::warn!(%guild, ?error, "panneau du cycle : mise à jour impossible");
                        }
                    }
                }
                Err(error) => tracing::error!(?error, "lecture des panneaux du cycle"),
            }
        }
    });
    tracing::info!("tâche du cycle démarrée (rappels, wipe et panneau chaque minute)");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discord::components::v2_text;
    use crate::modules::cycle::service::{NewCycle, Opened, WipeSource};
    use std::collections::HashSet;
    use std::sync::Mutex;

    /// Relève les messages au lieu de les envoyer.
    #[derive(Default)]
    struct Recorder {
        sent: Mutex<Vec<(String, String)>>,
        /// Notifications personnelles demandées : serveur, texte, salon de mention.
        notified: Mutex<Vec<(String, String, Option<String>)>>,
        fail: bool,
        /// Membres actuels du clan.
        clan: HashSet<String>,
        /// La liste du clan ne se lit pas.
        clan_fails: bool,
    }

    impl Recorder {
        fn take(&self) -> Vec<(String, String)> {
            std::mem::take(&mut *self.sent.lock().unwrap())
        }
    }

    impl Announcer for Recorder {
        async fn post(&self, channel_id: &str, message: Outgoing) -> Result<()> {
            if self.fail {
                anyhow::bail!("Discord refuse");
            }
            let text = message.content.clone().unwrap_or_else(|| v2_text(&message.components));
            self.sent.lock().unwrap().push((channel_id.to_owned(), text));
            Ok(())
        }

        async fn notify(&self, guild: &str, text: &str, channel_id: Option<&str>) -> Result<()> {
            let entry = (guild.to_owned(), text.to_owned(), channel_id.map(str::to_owned));
            self.notified.lock().unwrap().push(entry);
            Ok(())
        }

        async fn clan(&self, _guild: &str) -> Result<HashSet<String>> {
            if self.clan_fails {
                anyhow::bail!("cache illisible");
            }
            Ok(self.clan.clone())
        }
    }

    fn at(day: i8, hour: i8) -> DbTime {
        crate::util::time::utc(2026, 12, day, hour, 0, 0)
    }

    async fn temp_db() -> (SqlitePool, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("cycle-cron-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        (db, dir)
    }

    async fn open(db: &SqlitePool, guild: &str) -> service::Cycle {
        let new = NewCycle {
            guild,
            server_id: "EU-0 1810",
            server_name: Some("Burning Peak"),
            opened_at: at(1, 17),
            wipe_at: at(8, 17),
            source: WipeSource::Computed,
            by: "lead",
        };
        match service::open(db, new, at(2, 9)).await.unwrap() {
            Opened::New(cycle) | Opened::Already(cycle) => cycle,
        }
    }

    async fn announce_in(db: &SqlitePool, guild: &str, channel: &str, role: Option<&str>) {
        let changes = config::Changes {
            announce_channel_id: Some(channel.to_owned()),
            announce_role_id: role.map(str::to_owned),
            ..Default::default()
        };
        config::update(db, guild, &changes, at(1, 0)).await.unwrap();
    }

    #[tokio::test]
    async fn reminders_go_out_once_in_the_announce_channel() {
        let (db, dir) = temp_db().await;
        let cycle = open(&db, "g1").await;
        announce_in(&db, "g1", "20", Some("30")).await;
        let out = Recorder::default();

        assert_eq!(tick(&db, at(7, 9), &out).await.unwrap(), Report::default());
        assert!(out.take().is_empty());

        // La veille : rappel avec le rôle, le temps restant et la règle de prison.
        let report = tick(&db, at(7, 18), &out).await.unwrap();
        assert_eq!(report.guilds, BTreeSet::from(["g1".to_owned()]));
        let sent = out.take();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].0, "20");
        assert!(sent[0].1.contains("<@&30>") && sent[0].1.contains("dans 23 h 00 min"), "{}", sent[0].1);
        assert!(sent[0].1.contains("Convertis ton argent"));
        // Chacun est aussi prévenu selon ses notifications, sans l'appel au rôle.
        let notified = std::mem::take(&mut *out.notified.lock().unwrap());
        assert_eq!(notified.len(), 1);
        let (guild, text, channel) = &notified[0];
        assert_eq!((guild.as_str(), channel.as_deref()), ("g1", Some("20")));
        assert!(text.contains("dans 23 h 00 min") && !text.contains("<@&"), "{text}");
        assert!(tick(&db, at(7, 19), &out).await.unwrap().guilds.is_empty());
        assert!(out.notified.lock().unwrap().is_empty(), "une seule fois");
        assert!(out.take().is_empty());

        // Dernière heure : le second rappel.
        tick(&db, at(8, 16), &out).await.unwrap();
        assert!(out.take()[0].1.starts_with("🚨 <@&30> **Wipe de EU-0 1810 · Burning Peak dans 1 h 00 min**"));
        assert_eq!(service::active(&db, "g1").await.unwrap()[0].reminded_hour_at, Some(at(8, 16)));
        assert_eq!(service::active(&db, "g1").await.unwrap()[0].id, cycle.id);

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_refused_reminder_is_tried_again_and_no_channel_means_no_message() {
        let (db, dir) = temp_db().await;
        open(&db, "g1").await;
        open(&db, "g2").await;
        announce_in(&db, "g1", "20", None).await;

        // Discord refuse : rien n'est noté pour g1, le rappel repartira.
        let failing = Recorder { fail: true, ..Default::default() };
        let report = tick(&db, at(7, 18), &failing).await.unwrap();
        // g2 n'a pas de salon d'annonce : rappel noté sans message, notifications personnelles quand même.
        assert_eq!(report.guilds, BTreeSet::from(["g2".to_owned()]));
        let notified = failing.notified.lock().unwrap().clone();
        assert_eq!(notified.iter().map(|(g, _, c)| (g.as_str(), c.clone())).collect::<Vec<_>>(), [("g2", None)]);

        let out = Recorder::default();
        let report = tick(&db, at(7, 19), &out).await.unwrap();
        assert_eq!(report.guilds, BTreeSet::from(["g1".to_owned()]));
        let sent = out.take();
        assert_eq!(sent.len(), 1);
        assert!(!sent[0].1.contains("<@&"), "pas de rôle réglé, pas de mention");

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn at_the_wipe_the_cycle_closes_once_with_its_summary() {
        let (db, dir) = temp_db().await;
        let cycle = open(&db, "g1").await;
        announce_in(&db, "g1", "20", None).await;
        service::set_goal(&db, "g1", 1, "Base posée").await.unwrap();
        let proposal = service::propose(&db, "g1", "EU-0 2000", None, "u1", at(7, 9)).await.unwrap();
        service::vote(&db, "g1", "u1", &proposal).await.unwrap();
        // Un membre lié qui a joué 2 h pendant le cycle, et 5 h avant.
        sqlx::query(
            r#"INSERT INTO "SteamLink" ("guildId", "userId", "steamId", "linkedById", "linkedAt")
               VALUES ('g1', 'u1', '765', 'u1', ?)"#,
        )
        .bind(at(1, 0))
        .execute(&db)
        .await
        .unwrap();
        for (start, end) in [(at(2, 20), at(2, 22)), (DbTime(at(1, 0).0 - crate::util::time::days(3)), at(1, 0))] {
            sqlx::query(
                r#"INSERT INTO "PlaySession" ("guildId", "userId", "startedAt", "lastSeenAt", "endedAt")
                   VALUES ('g1', 'u1', ?, ?, ?)"#,
            )
            .bind(start)
            .bind(end)
            .bind(end)
            .execute(&db)
            .await
            .unwrap();
        }
        // u1 est du clan ; u2, qui a quitté le rang, a joué plus mais n'apparaît pas.
        sqlx::query(
            r#"INSERT INTO "PlaySession" ("guildId", "userId", "startedAt", "lastSeenAt", "endedAt")
               VALUES ('g1', 'u2', ?, ?, ?)"#,
        )
        .bind(at(3, 10))
        .bind(at(3, 20))
        .bind(at(3, 20))
        .execute(&db)
        .await
        .unwrap();
        let out = Recorder { clan: HashSet::from(["u1".to_owned()]), ..Default::default() };

        // Avant le wipe : rien à clore (seul le rappel de l'heure part).
        assert!(tick(&db, at(8, 16), &out).await.unwrap().closed.is_empty());
        out.take();

        let report = tick(&db, at(8, 17), &out).await.unwrap();
        assert_eq!(report.closed, std::slice::from_ref(&cycle.id));
        let sent = out.take();
        assert_eq!(sent.len(), 1);
        let bilan = &sent[0].1;
        assert!(bilan.contains("Bilan du cycle — EU-0 1810 · Burning Peak"));
        assert!(bilan.contains("1. <@u1> — 2 h 00 min"), "seul le temps du cycle compte : {bilan}");
        assert!(bilan.contains("J1 — Base posée"));
        assert!(bilan.contains("🏅 Distinctions"), "{bilan}");
        assert!(bilan.contains("⏱️ **Pilier du serveur** — <@u1> (2 h 00 min)"), "{bilan}");
        assert!(!bilan.contains("**Pilier du serveur** — <@u2>"), "seuls les membres du clan : {bilan}");

        // Le vote est vidé, le cycle archivé avec ses objectifs, et rien ne repart.
        assert!(service::tally(&db, "g1").await.unwrap().is_empty());
        assert!(service::active(&db, "g1").await.unwrap().is_empty());
        assert_eq!(service::archive(&db, "g1", 10).await.unwrap()[0].id, cycle.id);
        assert_eq!(
            summary::archived_goals(&db, "g1", &cycle.id).await.unwrap(),
            Some(vec![(1, "Base posée".to_owned())])
        );
        assert_eq!(tick(&db, at(8, 18), &out).await.unwrap(), Report::default());
        assert!(out.take().is_empty());

        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn the_summary_goes_out_even_when_the_clan_cannot_be_read() {
        let (db, dir) = temp_db().await;
        open(&db, "g1").await;
        announce_in(&db, "g1", "20", None).await;
        let out = Recorder { clan_fails: true, ..Default::default() };
        assert_eq!(tick(&db, at(8, 17), &out).await.unwrap().closed.len(), 1);
        let sent = out.take();
        assert!(sent.iter().any(|(_, text)| text.contains("Aucune distinction ce cycle.")), "{sent:?}");
        db.close().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
