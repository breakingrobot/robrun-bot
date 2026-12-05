//! `/notifications` : voir ses réglages, régler un type (message privé,
//! mention, rien), ses heures de silence, et, pour le staff, le défaut du
//! serveur. Les mêmes réglages passent par le site (`web::api::notifications`).

use super::{Delivery, Kind, QuietHours, Source, adjustable_kind, effective, service};
use crate::{
    discord::{
        interaction::{GUILD_ONLY, Ix, Reply},
        options::Options,
        site,
    },
    modules::{
        audit::{self, Action, Entry},
        permissions::{self, Perm},
    },
    util::time::DbTime,
};
use anyhow::Result;
use std::collections::HashMap;
use twilight_model::application::{
    command::{Command, CommandType},
    interaction::InteractionContextType,
};
use twilight_util::builder::command::{CommandBuilder, StringBuilder, SubCommandBuilder};

/// Choix « suivre le défaut » (membre) ou « défaut d'usine » (staff).
const RESET: &str = "defaut";

pub fn definition() -> Command {
    let kinds = || Kind::adjustable().map(|kind| (kind.label().to_owned(), kind.code().to_owned()));
    let deliveries = |reset: &str| {
        Delivery::ALL
            .iter()
            .map(|delivery| (delivery.label().to_owned(), delivery.code().to_owned()))
            .chain([(reset.to_owned(), RESET.to_owned())])
            .collect::<Vec<_>>()
    };
    CommandBuilder::new("notifications", "Tes notifications : message privé, mention ou rien", CommandType::ChatInput)
        .contexts([InteractionContextType::Guild])
        .option(SubCommandBuilder::new("voir", "Tes réglages de notifications et tes heures de silence"))
        .option(
            SubCommandBuilder::new("regler", "Choisis comment être prévenu pour un type de notification")
                .option(StringBuilder::new("type", "Type de notification").required(true).choices(kinds()))
                .option(
                    StringBuilder::new("facon", "Message privé, mention, rien, ou le défaut du serveur")
                        .required(true)
                        .choices(deliveries("Défaut du serveur")),
                ),
        )
        .option(
            SubCommandBuilder::new("silence", "Heures de silence (heure de Paris) ; sans heure : retirées")
                .option(StringBuilder::new("debut", "Début, HH:MM (ex. 23:00)").max_length(5))
                .option(StringBuilder::new("fin", "Fin, HH:MM (ex. 07:30)").max_length(5)),
        )
        .option(
            SubCommandBuilder::new("defaut", "Staff : façon de prévenir par défaut sur le serveur")
                .option(StringBuilder::new("type", "Type de notification").required(true).choices(kinds()))
                .option(
                    StringBuilder::new("facon", "Message privé, mention, rien, ou le défaut d'usine")
                        .required(true)
                        .choices(deliveries("Défaut d'usine")),
                ),
        )
        .build()
}

pub async fn handle(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    let guild = guild_id.to_string();
    let text = |name: &str| options.string(name).unwrap_or_default();
    match options.sub() {
        "voir" => show(ix, &guild).await,
        "regler" => choose(ix, &guild, &text("type"), &text("facon")).await,
        "silence" => quiet(ix, &guild, &text("debut"), &text("fin")).await,
        "defaut" => set_default(ix, &guild, &text("type"), &text("facon")).await,
        _ => Ok(()),
    }
}

/// Droit de régler et appartenance au clan : rien au nom de quelqu'un d'extérieur.
async fn may_adjust(ix: &Ix) -> Result<bool> {
    Ok(permissions::require(ix, Perm::NotificationsRegler).await?
        && permissions::require_member(ix, ix.user_id(), &ix.username()).await?)
}

/// Façon choisie : `None` pour revenir au défaut ; l'erreur dit quoi faire.
fn parse_delivery(code: &str) -> Result<Option<Delivery>, String> {
    if code.trim() == RESET {
        return Ok(None);
    }
    Delivery::from_code(code)
        .map(Some)
        .ok_or_else(|| "Façon inconnue : choisis Message privé, Mention, Rien ou le défaut.".to_owned())
}

async fn show(ix: &Ix, guild: &str) -> Result<()> {
    // Lecture seule : pas de garde membre (comme la page du site).
    if !permissions::require(ix, Perm::NotificationsRegler).await? {
        return Ok(());
    }
    let me = ix.user_id().to_string();
    let db = &ix.ctx.db;
    let text = overview(
        &service::choices(db, guild, &me).await?,
        &service::defaults(db, guild).await?,
        service::quiet(db, guild, &me).await?,
    );
    let link = ix.guild_id().and_then(|guild_id| site::url(&ix.ctx, guild_id, site::Page::Notifications));
    let text = match link {
        Some(link) => format!("{text}\n\nRéglages aussi sur le site : {link}"),
        None => text,
    };
    ix.reply(Reply::ephemeral(text)).await
}

async fn choose(ix: &Ix, guild: &str, kind: &str, delivery: &str) -> Result<()> {
    if !may_adjust(ix).await? {
        return Ok(());
    }
    let (kind, delivery) = match (adjustable_kind(kind), parse_delivery(delivery)) {
        (Ok(kind), Ok(delivery)) => (kind, delivery),
        (Err(message), _) | (_, Err(message)) => return ix.reply(Reply::ephemeral(message)).await,
    };
    let me = ix.user_id().to_string();
    service::set_choice(&ix.ctx.db, guild, &me, kind, delivery, DbTime::now()).await?;
    let default = service::defaults(&ix.ctx.db, guild).await?.remove(&kind);
    let (applied, _) = effective(kind, delivery, default);
    let how = match delivery {
        Some(_) => applied.label().to_owned(),
        None => format!("défaut du serveur ({})", applied.label().to_lowercase()),
    };
    ix.reply(Reply::ephemeral(format!("🔔 **{}** : {how}.", kind.label()))).await
}

async fn quiet(ix: &Ix, guild: &str, start: &str, end: &str) -> Result<()> {
    if !may_adjust(ix).await? {
        return Ok(());
    }
    let quiet = match (start.trim(), end.trim()) {
        ("", "") => None,
        (start, end) => match QuietHours::parse(start, end) {
            Ok(quiet) => Some(quiet),
            Err(message) => return ix.reply(Reply::ephemeral(message)).await,
        },
    };
    let me = ix.user_id().to_string();
    service::set_quiet(&ix.ctx.db, guild, &me, quiet, DbTime::now()).await?;
    let text = match quiet {
        Some(quiet) => format!(
            "🌙 Heures de silence : **{}** (heure de Paris). Les rappels d'op où tu viens arrivent quand même.",
            quiet.label()
        ),
        None => "🌙 Heures de silence retirées.".to_owned(),
    };
    ix.reply(Reply::ephemeral(text)).await
}

async fn set_default(ix: &Ix, guild: &str, kind: &str, delivery: &str) -> Result<()> {
    if !permissions::require(ix, Perm::NotificationsDefauts).await? {
        return Ok(());
    }
    let (kind, delivery) = match (adjustable_kind(kind), parse_delivery(delivery)) {
        (Ok(kind), Ok(delivery)) => (kind, delivery),
        (Err(message), _) | (_, Err(message)) => return ix.reply(Reply::ephemeral(message)).await,
    };
    let me = ix.user_id().to_string();
    service::set_default(&ix.ctx.db, guild, kind, delivery, &me, DbTime::now()).await?;
    audit::record(ix, Entry::new(Action::NotificationDefault, None, journal_default(kind, delivery))).await;
    ix.ctx.events.publish(guild, crate::events::Topic::Config);
    ix.reply(Reply::ephemeral(format!("🔔 Par défaut sur le serveur, {}.", journal_default(kind, delivery)))).await
}

/// Ligne du journal : « Alerte raid (défenseurs en jeu) : mention ».
pub fn journal_default(kind: Kind, delivery: Option<Delivery>) -> String {
    let how = delivery.map_or_else(
        || format!("défaut d'usine ({})", kind.factory_default().label().to_lowercase()),
        |delivery| delivery.label().to_lowercase(),
    );
    format!("{} : {how}", kind.label())
}

/// Réglages d'un membre, type par type, avec leur source.
pub fn overview(
    choices: &HashMap<Kind, Delivery>,
    defaults: &HashMap<Kind, Delivery>,
    quiet: Option<QuietHours>,
) -> String {
    let mut lines = vec!["🔔 **Tes notifications**".to_owned()];
    for kind in Kind::shown() {
        let (delivery, source) = effective(kind, choices.get(&kind).copied(), defaults.get(&kind).copied());
        let source = match source {
            Source::Imposed => " · imposé",
            Source::Choice => "",
            Source::Staff | Source::Factory => " · défaut du serveur",
        };
        lines.push(format!("• {} : **{}**{source}", kind.label(), delivery.label()));
    }
    lines.push(match quiet {
        Some(quiet) => format!("🌙 Heures de silence : **{}** (heure de Paris)", quiet.label()),
        None => "🌙 Pas d'heures de silence : `/notifications silence debut:23:00 fin:07:30`".to_owned(),
    });
    lines.push("Changer : `/notifications regler`.".to_owned());
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_overview_says_where_each_setting_comes_from() {
        let choices = HashMap::from([(Kind::RaidAlert, Delivery::Mention)]);
        let defaults = HashMap::from([(Kind::TeamOnline, Delivery::Off)]);
        let text = overview(&choices, &defaults, QuietHours::new(23 * 60, 7 * 60));
        assert!(text.contains("• Alerte raid (défenseurs en jeu) : **Mention**\n"), "{text}");
        assert!(text.contains("• Mon équipe se connecte : **Rien** · défaut du serveur"), "{text}");
        assert!(text.contains("• Rappels d'op : **Message privé** · imposé"), "{text}");
        assert!(text.contains("**23:00 → 07:00**"), "{text}");
        assert!(overview(&HashMap::new(), &HashMap::new(), None).contains("Pas d'heures de silence"));
    }

    #[test]
    fn a_delivery_is_a_choice_or_a_return_to_the_default() {
        assert_eq!(parse_delivery("mention"), Ok(Some(Delivery::Mention)));
        assert_eq!(parse_delivery(RESET), Ok(None));
        assert!(parse_delivery("sms").is_err());
        assert_eq!(journal_default(Kind::RaidAlert, Some(Delivery::Off)), "Alerte raid (défenseurs en jeu) : rien");
        assert_eq!(
            journal_default(Kind::CycleReminder, None),
            "Rappels du wipe (24 h et 1 h avant) : défaut d'usine (rien)"
        );
    }
}
