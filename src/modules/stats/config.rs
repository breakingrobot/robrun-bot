//! Réglages des stats par serveur Discord (`StatsConfig`) : salon du panneau
//! permanent des classements et message publié.

use crate::discord::rights::Problem;
use crate::modules::{
    permissions::Level,
    status::{ModuleStatus, module, optional_ref, required},
    status_lot1::Probe,
};
use crate::util::time::DbTime;
use anyhow::Result;
use sqlx::SqlitePool;

#[derive(Clone, Debug, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct StatsConfig {
    #[sqlx(rename = "channelId")]
    pub channel_id: Option<String>,
    #[sqlx(rename = "panelMessageId")]
    pub panel_message_id: Option<String>,
}

pub async fn get(db: &SqlitePool, guild: &str) -> Result<StatsConfig> {
    Ok(sqlx::query_as(r#"SELECT "channelId", "panelMessageId" FROM "StatsConfig" WHERE "guildId" = ?"#)
        .bind(guild)
        .fetch_optional(db)
        .await?
        .unwrap_or_default())
}

/// Changement demandé par `/config stats`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// Salon du panneau. Un nouveau salon oublie l'ancien panneau.
    Channel(String),
    /// Plus de panneau : salon et message oubliés.
    Stop,
}

pub async fn update(db: &SqlitePool, guild: &str, change: &Change, now: DbTime) -> Result<StatsConfig> {
    let channel = match change {
        Change::Channel(id) => Some(id.as_str()),
        Change::Stop => None,
    };
    sqlx::query(
        r#"INSERT INTO "StatsConfig" ("guildId", "channelId", "updatedAt") VALUES (?1, ?2, ?3)
           ON CONFLICT ("guildId") DO UPDATE SET
               "panelMessageId" = CASE WHEN ?2 IS NOT "StatsConfig"."channelId"
                                       THEN NULL ELSE "StatsConfig"."panelMessageId" END,
               "channelId" = ?2,
               "updatedAt" = ?3"#,
    )
    .bind(guild)
    .bind(channel)
    .bind(now)
    .execute(db)
    .await?;
    get(db, guild).await
}

/// Retient le message du panneau, après l'avoir (re)publié dans `channel`.
/// `false` si le salon réglé n'est plus celui-là (changé ou arrêté entre-temps) :
/// rien n'est retenu.
pub async fn set_panel_message(db: &SqlitePool, guild: &str, channel: &str, message_id: &str) -> Result<bool> {
    let done = sqlx::query(r#"UPDATE "StatsConfig" SET "panelMessageId" = ? WHERE "guildId" = ? AND "channelId" = ?"#)
        .bind(message_id)
        .bind(guild)
        .bind(channel)
        .execute(db)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Oublie le message du panneau (retiré d'un salon devenu visible de tous).
pub async fn clear_panel_message(db: &SqlitePool, guild: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "StatsConfig" SET "panelMessageId" = NULL WHERE "guildId" = ?"#)
        .bind(guild)
        .execute(db)
        .await?;
    Ok(())
}

/// Serveurs Discord qui ont un panneau des classements.
pub async fn guilds_with_panel(db: &SqlitePool) -> Result<Vec<String>> {
    let rows: Vec<(String,)> =
        sqlx::query_as(r#"SELECT "guildId" FROM "StatsConfig" WHERE "channelId" IS NOT NULL"#).fetch_all(db).await?;
    Ok(rows.into_iter().map(|(guild,)| guild).collect())
}

/// Refus d'un salon que tout le serveur voit : le panneau contournerait `stats.voir`.
pub const PUBLIC_CHANNEL: &str = "Ce salon est visible de tout le serveur : choisis un salon réservé au clan.";
/// Le panneau, dans les messages sur les droits du bot (`discord::rights`).
pub const WHAT: &str = "le panneau des classements";
/// Le salon du panneau est devenu visible de tous, sur Discord.
pub const BECAME_PUBLIC: &str =
    "Salon devenu visible de tout le serveur : le panneau n'y est plus publié. Choisis un salon réservé au clan.";
/// Le même, en une ligne pour `/config etat` (Discord et site).
pub const BECAME_PUBLIC_SHORT: &str = "salon devenu visible de tout le serveur : le panneau n'y est plus publié";

/// Ce qui empêche le panneau d'être publié dans son salon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Blocker {
    /// Droits manquants au bot, d'après le cache.
    Rights(Problem),
    /// Salon visible de @everyone : le panneau contournerait `stats.voir`.
    Public,
}

impl Blocker {
    /// Pour une réponse sur Discord.
    pub fn for_discord(&self) -> String {
        match self {
            Self::Rights(problem) => problem.for_discord(),
            Self::Public => BECAME_PUBLIC.to_owned(),
        }
    }

    /// Une ligne pour `/config etat`, lue aussi sur le site (pas de mention, pas de tutoiement).
    pub fn short(&self) -> String {
        match self {
            Self::Rights(problem) => problem.short(),
            Self::Public => BECAME_PUBLIC_SHORT.to_owned(),
        }
    }
}

/// Ce qui bloque le panneau : les droits manquants d'abord, puis la visibilité du salon.
pub fn blocker(rights: Option<Problem>, everyone_sees: bool) -> Option<Blocker> {
    rights.map(Blocker::Rights).or_else(|| everyone_sees.then_some(Blocker::Public))
}

/// Ce que le bot sait du salon demandé à `/config stats salon:`, lu dans le cache.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelCheck {
    pub channel: String,
    /// Droit qui manque au bot pour publier, rédigé.
    pub bot_problem: Option<String>,
    /// @everyone voit le salon.
    pub everyone_sees: bool,
    /// Niveau réglé de `stats.voir`.
    pub voir: Level,
}

/// Ce que fait `/config stats`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    /// Afficher le réglage (rien d'écrit, rien de journalisé).
    Show,
    /// Refuser sans rien écrire.
    Refuse(String),
    /// Plus de panneau ; `old` : (salon, message) du panneau à retirer.
    Stop { old: Option<(String, String)> },
    /// Régler le salon et publier ; `old` : panneau d'un autre salon à retirer ;
    /// `warning` : avertissement sans refus.
    Set { channel: String, old: Option<(String, String)>, warning: Option<String> },
}

/// Décide de `/config stats` d'après le réglage actuel et les options.
pub fn plan(before: &StatsConfig, salon: Option<&ChannelCheck>, stop: bool) -> Plan {
    let panel = |keep: Option<&str>| match (&before.channel_id, &before.panel_message_id) {
        (Some(channel), Some(message)) if Some(channel.as_str()) != keep => Some((channel.clone(), message.clone())),
        _ => None,
    };
    match (salon, stop) {
        (Some(_), true) => Plan::Refuse(
            "Choisis : `salon:` pour publier le panneau, ou `arreter:true` pour le retirer, pas les deux.".to_owned(),
        ),
        (None, false) => Plan::Show,
        (None, true) => Plan::Stop { old: panel(None) },
        (Some(check), false) => {
            if let Some(problem) = &check.bot_problem {
                Plan::Refuse(format!("{problem} Rien n'est enregistré."))
            } else if check.everyone_sees {
                Plan::Refuse(PUBLIC_CHANNEL.to_owned())
            } else {
                let warning = (check.voir > Level::Membre).then(|| {
                    format!(
                        "`stats.voir` est réservé {} : le panneau reste visible de tous ceux qui voient ce salon.",
                        check.voir.who()
                    )
                });
                Plan::Set { channel: check.channel.clone(), old: panel(Some(&check.channel)), warning }
            }
        }
    }
}

/// État pour `/config etat` et le site. Le panneau est facultatif (`/stats`
/// et le site suffisent) ; réglé, il doit pouvoir être publié : `blocked` dit
/// ce qui l'en empêche (droit manquant au bot, salon visible de tous).
pub fn status(config: &StatsConfig, channel: Probe, blocked: Option<String>) -> ModuleStatus {
    const LABEL: &str = "Salon du panneau des classements";
    const FIX: &str = "/config stats salon:#…";
    let state = channel(config.channel_id.as_deref());
    let check = match (state, blocked) {
        (Some(Ok(())), Some(problem)) => required(LABEL, false, Some(problem), FIX),
        (state, _) => optional_ref(LABEL, state, "Pas de panneau permanent : `/stats` et le site suffisent.", FIX),
    };
    module("stats", "Stats et classements", true, vec![check])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::status::Status;

    #[tokio::test]
    async fn the_panel_channel_is_kept_per_guild_and_stopping_forgets_it() {
        let dir = std::env::temp_dir().join(format!("stats-config-test-{}", uuid::Uuid::new_v4()));
        let db = crate::db::open_main(&dir.join("bot.db")).await.unwrap();
        assert_eq!(get(&db, "g1").await.unwrap(), StatsConfig::default());
        update(&db, "g1", &Change::Channel("10".into()), DbTime::now()).await.unwrap();
        assert!(set_panel_message(&db, "g1", "10", "99").await.unwrap());
        let same = update(&db, "g1", &Change::Channel("10".into()), DbTime::now()).await.unwrap();
        assert_eq!(same.panel_message_id.as_deref(), Some("99"), "même salon : le panneau reste");
        let moved = update(&db, "g1", &Change::Channel("11".into()), DbTime::now()).await.unwrap();
        assert_eq!((moved.channel_id.as_deref(), moved.panel_message_id), (Some("11"), None));
        update(&db, "g2", &Change::Channel("20".into()), DbTime::now()).await.unwrap();
        assert_eq!(guilds_with_panel(&db).await.unwrap().len(), 2);

        assert!(!set_panel_message(&db, "g1", "10", "97").await.unwrap(), "ancien salon : message oublié");
        assert_eq!(get(&db, "g1").await.unwrap().panel_message_id, None);
        assert!(set_panel_message(&db, "g1", "11", "98").await.unwrap());
        clear_panel_message(&db, "g1").await.unwrap();
        assert_eq!(get(&db, "g1").await.unwrap().panel_message_id, None);
        assert!(set_panel_message(&db, "g1", "11", "98").await.unwrap());
        let stopped = update(&db, "g1", &Change::Stop, DbTime::now()).await.unwrap();
        assert_eq!(stopped, StatsConfig::default(), "arrêter oublie salon et message");
        assert_eq!(guilds_with_panel(&db).await.unwrap(), ["g2"]);
        assert_eq!(get(&db, "g2").await.unwrap().channel_id.as_deref(), Some("20"), "borné au serveur");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_panel_the_bot_cannot_post_is_a_blocking_problem() {
        let probe = |id: Option<&str>| id.map(|id| if id == "9" { Err("introuvable".to_owned()) } else { Ok(()) });
        let fresh = status(&StatsConfig::default(), &probe, None);
        assert_eq!(fresh.status, Status::Ok, "le panneau est facultatif");
        assert_eq!(fresh.checks[0].fix.as_deref(), Some("/config stats salon:#…"));
        let set = StatsConfig { channel_id: Some("1".into()), ..StatsConfig::default() };
        assert_eq!(status(&set, &probe, None).status, Status::Ok);
        let blocked = status(&set, &probe, Some("Il manque « Intégrer des liens ».".into()));
        assert_eq!(blocked.status, Status::Incomplete, "droit manquant : bloquant");
        assert!(!blocked.checks[0].ok);
        assert!(blocked.checks[0].detail.as_deref().unwrap().contains("Intégrer des liens"));
        let deleted = StatsConfig { channel_id: Some("9".into()), ..StatsConfig::default() };
        assert_eq!(status(&deleted, &probe, None).status, Status::Incomplete, "salon réglé puis supprimé");
        let public = status(&set, &probe, blocker(None, true).map(|b| b.short()));
        assert_eq!(public.status, Status::Incomplete, "salon devenu visible de tous : bloquant");
        assert_eq!(public.checks[0].detail.as_deref(), Some(BECAME_PUBLIC_SHORT));
        assert_eq!(blocker(None, false), None);
    }

    fn missing_embed() -> Problem {
        use crate::discord::rights::{Blocked, Channel};
        let channel = Channel { id: "55".into(), name: Some("classements".into()) };
        Problem { what: WHAT.into(), channel, update: true, blocked: Blocked::Missing(vec!["Intégrer des liens"]) }
    }

    #[test]
    fn the_blocker_says_it_on_discord_and_in_one_line_for_the_site() {
        let rights = blocker(Some(missing_embed()), true).expect("bloqué");
        assert!(matches!(rights, Blocker::Rights(_)), "le droit manquant d'abord");
        assert!(rights.for_discord().contains("<#55>") && rights.for_discord().contains("Intégrer des liens"));
        assert_eq!(rights.short(), "il me manque « Intégrer des liens » dans #classements");
        let public = Blocker::Public;
        assert!(public.for_discord().contains("réservé au clan"));
        for line in [rights.short(), public.short()] {
            assert!(!line.contains("<#") && !line.contains("Choisis"), "lisible sur le site : {line}");
        }
    }

    fn check(channel: &str) -> ChannelCheck {
        ChannelCheck { channel: channel.to_owned(), bot_problem: None, everyone_sees: false, voir: Level::Membre }
    }

    fn published(channel: &str, message: &str) -> StatsConfig {
        StatsConfig { channel_id: Some(channel.into()), panel_message_id: Some(message.into()) }
    }

    #[test]
    fn config_stats_shows_refuses_or_stops_without_publishing_anywhere_public() {
        let before = published("10", "99");
        assert_eq!(plan(&before, None, false), Plan::Show);
        assert!(matches!(plan(&before, Some(&check("11")), true), Plan::Refuse(text) if text.contains("pas les deux")));
        assert_eq!(plan(&before, None, true), Plan::Stop { old: Some(("10".into(), "99".into())) });
        assert_eq!(plan(&StatsConfig::default(), None, true), Plan::Stop { old: None });

        let public = ChannelCheck { everyone_sees: true, ..check("11") };
        assert_eq!(plan(&before, Some(&public), false), Plan::Refuse(PUBLIC_CHANNEL.to_owned()));
        let mute =
            ChannelCheck { bot_problem: Some("Le bot n'a pas le droit « Voir le salon ».".into()), ..check("11") };
        assert!(matches!(plan(&before, Some(&mute), false), Plan::Refuse(text) if text.contains("Voir le salon")));
    }

    #[test]
    fn a_new_channel_removes_the_old_panel_and_a_raised_right_only_warns() {
        let before = published("10", "99");
        assert_eq!(
            plan(&before, Some(&check("11")), false),
            Plan::Set { channel: "11".into(), old: Some(("10".into(), "99".into())), warning: None }
        );
        assert_eq!(
            plan(&before, Some(&check("10")), false),
            Plan::Set { channel: "10".into(), old: None, warning: None },
            "même salon : le panneau est réédité, pas retiré"
        );
        let restricted = ChannelCheck { voir: Level::Grade, ..check("11") };
        let Plan::Set { warning: Some(warning), .. } = plan(&before, Some(&restricted), false) else {
            panic!("avertissement attendu, sans refus");
        };
        assert!(warning.contains("lieutenants") && warning.contains("visible"), "{warning}");
    }
}
