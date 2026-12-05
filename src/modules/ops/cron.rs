//! Tâche de chaque minute des ops : rappels (1 h et 15 min avant, en message
//! privé à qui vient ; mention du rôle membre dans le fil à 1 h), annonces de
//! phase des conflits, ouverture et fermeture du vocal d'op. Une op close reste
//! suivie tant que son vocal n'a pas pu être supprimé (1 h d'essais au plus).

use super::{
    Kind, PhaseKind, Reminder, Status, Step, phases, plan, publish,
    service::{self, Op},
    views, voice_removal_given_up,
};
use crate::{
    context::{Context, Ctx},
    discord::messages::{Mentions, Outgoing, parse_id},
    modules::{
        notifications::{self, send::Notice},
        permissions::service as permissions,
    },
    util::time::DbTime,
};
use anyhow::Result;
use std::time::Duration;

const INTERVAL: Duration = Duration::from_secs(60);

/// Lance la tâche de chaque minute.
pub fn spawn(ctx: Context) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            if let Err(error) = tick(&ctx, DbTime::now()).await {
                tracing::error!(?error, "tâche des ops");
            }
        }
    });
    tracing::info!("tâche des ops démarrée (rappels, phases et vocaux chaque minute)");
}

async fn tick(ctx: &Ctx, now: DbTime) -> Result<()> {
    for op in service::watched_everywhere(&ctx.db).await? {
        let mut changed = false;
        for step in plan(&op, now) {
            match run(ctx, &op, step, now).await {
                Ok(done) => changed |= done,
                Err(error) => {
                    tracing::warn!(guild = %op.guild_id, op_id = %op.id, ?step, ?error, "op : étape impossible");
                }
            }
        }
        // Phase en cours et vocal se lisent sur le message de l'op : mis à jour
        // seulement si quelque chose a changé (un échec ne réédite pas chaque minute).
        if changed && op.is_open() {
            publish::refresh(ctx, &op.guild_id, &op.id).await;
        }
    }
    Ok(())
}

/// Fait une étape ; `true` si l'op a changé.
async fn run(ctx: &Ctx, op: &Op, step: Step, now: DbTime) -> Result<bool> {
    let guild = &op.guild_id;
    match step {
        Step::OpenVoice => {
            // Ouverture impossible (catégorie supprimée, droits) : notée quand même, pas de nouvel essai.
            let channel = publish::open_voice(ctx, op).await.unwrap_or_else(|error| {
                tracing::warn!(%guild, op_id = %op.id, ?error, "vocal d'op : création impossible");
                None
            });
            if !service::record_voice(&ctx.db, guild, &op.id, channel.as_deref(), now).await?
                && let Some(channel) = &channel
            {
                // Op close pendant la création : le salon ne doit pas rester.
                publish::drop_voice(ctx, channel).await;
            }
        }
        Step::RemoveVoice => {
            let Some(channel) = &op.voice_channel_id else { return Ok(false) };
            if !publish::drop_voice(ctx, channel).await {
                if !voice_removal_given_up(op.starts_at, op.closed_at, now) {
                    return Ok(false);
                }
                tracing::warn!(%guild, op_id = %op.id, %channel, "vocal d'op : suppression abandonnée");
            }
            service::set_voice(&ctx.db, guild, &op.id, None, now).await?;
        }
        Step::Remind(reminder) => {
            // Noté d'abord : un envoi qui échoue n'est pas répété chaque minute.
            service::mark_reminded(&ctx.db, guild, &op.id, reminder, now).await?;
            remind(ctx, op, reminder).await?;
        }
        Step::Phase(kind) => {
            service::set_phase_notified(&ctx.db, guild, &op.id, kind.code()).await?;
            publish::post_in_thread(ctx, op, &Outgoing::text(phase_text(op, kind))).await?;
        }
    }
    Ok(true)
}

/// Texte d'un rappel : l'op, quand, et le vocal s'il est ouvert.
pub fn reminder_text(op: &Op, link: Option<&str>) -> String {
    let at = op.starts_at.unix();
    let what = if op.kind().is_conflict() { "Le combat" } else { "L'op" };
    let mut text = format!("⏰ **{}** · {what} commence <t:{at}:R> (<t:{at}:t>).", views::op_title(op));
    if let Some(voice) = &op.voice_channel_id {
        text.push_str(&format!("\n🔊 Vocal d'op : <#{voice}>"));
    }
    if let Some(link) = link {
        text.push_str(&format!("\n{link}"));
    }
    text
}

/// Message privé à qui vient ; à 1 h, appel au rôle membre dans le fil.
async fn remind(ctx: &Ctx, op: &Op, reminder: Reminder) -> Result<()> {
    let link = publish::link(ctx, op).await?;
    let text = reminder_text(op, link.as_deref());
    let responses = service::responses(&ctx.db, &op.guild_id, &op.id).await?;
    // Imposé à qui vient : toujours en message privé, sans heures de silence.
    let coming: Vec<String> = responses.iter().filter(|r| r.status.coming()).map(|r| r.user_id.clone()).collect();
    let notice = Notice::dm_only(Outgoing::text(&text));
    if let Err(error) =
        notifications::send::deliver(ctx, &op.guild_id, notifications::Kind::OpReminder, &coming, &notice).await
    {
        tracing::warn!(guild = %op.guild_id, op_id = %op.id, ?error, "rappels d'op en message privé impossibles");
    }
    if reminder != Reminder::Hour {
        return Ok(());
    }
    let roles = permissions::roles(&ctx.db, &op.guild_id).await?;
    let Some(role) = roles.member.as_deref().and_then(parse_id) else { return Ok(()) };
    let coming = responses.iter().filter(|r| r.status.coming()).count();
    let late = responses.iter().filter(|r| r.status == Status::Retard).count();
    let at = op.starts_at.unix();
    let call = format!(
        "📣 <@&{role}> **{}** commence <t:{at}:R> : {coming} viennent (dont {late} en retard). Pas encore répondu ? \
         Présent, Retard ou Absent sur le message de l'op.",
        views::op_title(op)
    );
    let mentions = Mentions::Explicit { users: Vec::new(), roles: vec![role], everyone: false };
    publish::post_in_thread(ctx, op, &Outgoing::text(call).with_mentions(mentions)).await
}

/// Annonce d'une phase de conflit dans le fil de l'op.
pub fn phase_text(op: &Op, kind: PhaseKind) -> String {
    let phases = phases(op.kind(), op.starts_at);
    let phase = phases.iter().find(|p| p.kind == kind);
    let ends = phase.map_or(op.starts_at.unix(), |p| p.ends.unix());
    let combat = op.starts_at.unix();
    let claims = op.kind() == Kind::District;
    match kind {
        PhaseKind::Encheres => {
            let what = if claims { "Revendications ouvertes" } else { "Enchères ouvertes" };
            format!("🔨 **{what}** jusqu'à <t:{ends}:t> (<t:{ends}:R>). Combat <t:{combat}:t>.")
        }
        PhaseKind::Pause => {
            let what = if claims { "Fin des revendications" } else { "Fin des enchères" };
            let mut text = format!("⏸️ **{what}** : combat <t:{combat}:t> (<t:{combat}:R>).");
            if let Some(voice) = &op.voice_channel_id {
                text.push_str(&format!(" Rejoins le vocal d'op : <#{voice}>."));
            }
            text
        }
        PhaseKind::Combat => format!("⚔️ **Combat !** Fin prévue <t:{ends}:t>."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(day: i8, hour: i8, minute: i8) -> DbTime {
        crate::util::time::utc(2026, 12, day, hour, minute, 0)
    }

    /// Une op créée 30 min avant reçoit le premier rappel tout de suite : le texte
    /// donne l'heure relative réelle, jamais « dans 1 heure ».
    #[test]
    fn reminders_say_what_starts_when_and_where() {
        let mut op = Op::sample("op1", Kind::Commerce, "Port", Some(3), utc(5, 16, 30));
        let at = utc(5, 16, 30).unix();
        assert_eq!(
            reminder_text(&op, None),
            format!("⏰ **🏪 Conflit de commerce · Port** · Le combat commence <t:{at}:R> (<t:{at}:t>).")
        );
        op.voice_channel_id = Some("555".to_owned());
        let text = reminder_text(&op, Some("https://discord.com/channels/1/2/3"));
        assert!(text.contains("<#555>") && text.ends_with("/1/2/3"), "{text}");
        let raid = Op::sample("op2", Kind::Raid, "Raid", None, utc(5, 21, 0));
        assert!(reminder_text(&raid, None).contains("L'op commence"));
    }

    #[test]
    fn phase_announcements_give_the_next_time() {
        let op = Op::sample("op1", Kind::Commerce, "Port", Some(3), utc(5, 16, 30));
        let (end_auction, combat, end) = (utc(5, 15, 30).unix(), utc(5, 16, 30).unix(), utc(5, 17, 0).unix());
        assert!(phase_text(&op, PhaseKind::Encheres).contains(&format!("jusqu'à <t:{end_auction}:t>")));
        assert!(phase_text(&op, PhaseKind::Pause).contains(&format!("combat <t:{combat}:t>")));
        assert!(phase_text(&op, PhaseKind::Combat).contains(&format!("Fin prévue <t:{end}:t>")));
    }

    #[test]
    fn a_district_announces_claims_and_the_voice_channel_only_when_open() {
        let mut op = Op::sample("op1", Kind::District, "Docks", Some(12), utc(5, 18, 0));
        assert!(phase_text(&op, PhaseKind::Encheres).starts_with("🔨 **Revendications ouvertes**"));
        let pause = phase_text(&op, PhaseKind::Pause);
        assert!(pause.starts_with("⏸️ **Fin des revendications**") && !pause.contains("vocal"), "{pause}");
        op.voice_channel_id = Some("555".to_owned());
        assert!(phase_text(&op, PhaseKind::Pause).ends_with("Rejoins le vocal d'op : <#555>."));
    }
}
