//! Réglages du wiki par serveur Discord (`WikiConfig`) : salon du panneau
//! « Matériel par braquage » et message publié. État pour `/config etat` :
//! dernière lecture réussie du wiki (globale) et panneau du serveur.

use super::service::SyncState;
use crate::discord::rights::Problem;
use crate::modules::{
    permissions::Level,
    stats::config::Blocker,
    status::{Check, ModuleStatus, module, optional_ref, required},
    status_lot1::Probe,
};
use crate::util::time::{DbTime, format_date_label};
use anyhow::Result;
use sqlx::SqlitePool;

/// Le panneau, dans les messages sur les droits du bot (`discord::rights`).
pub const WHAT: &str = "le panneau du matériel des braquages";
/// Sans lecture réussie depuis trois jours, l'état signale un problème.
const STALE_AFTER: i64 = 3 * 24 * 3600;

#[derive(Clone, Debug, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct WikiConfig {
    #[sqlx(rename = "channelId")]
    pub channel_id: Option<String>,
    #[sqlx(rename = "panelMessageId")]
    pub panel_message_id: Option<String>,
}

pub async fn get(db: &SqlitePool, guild: &str) -> Result<WikiConfig> {
    Ok(sqlx::query_as(r#"SELECT "channelId", "panelMessageId" FROM "WikiConfig" WHERE "guildId" = ?"#)
        .bind(guild)
        .fetch_optional(db)
        .await?
        .unwrap_or_default())
}

/// Salon du panneau (un nouveau salon oublie l'ancien message) ; `None` : plus de panneau.
pub async fn set_channel(db: &SqlitePool, guild: &str, channel: Option<&str>, now: DbTime) -> Result<WikiConfig> {
    sqlx::query(
        r#"INSERT INTO "WikiConfig" ("guildId", "channelId", "updatedAt") VALUES (?1, ?2, ?3)
           ON CONFLICT ("guildId") DO UPDATE SET
               "panelMessageId" = CASE WHEN ?2 IS NOT "WikiConfig"."channelId"
                                       THEN NULL ELSE "WikiConfig"."panelMessageId" END,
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

/// Retient le message du panneau publié dans `channel` ; `false` si le salon
/// réglé a changé entre-temps (rien n'est retenu).
pub async fn set_panel_message(db: &SqlitePool, guild: &str, channel: &str, message_id: &str) -> Result<bool> {
    let done = sqlx::query(r#"UPDATE "WikiConfig" SET "panelMessageId" = ? WHERE "guildId" = ? AND "channelId" = ?"#)
        .bind(message_id)
        .bind(guild)
        .bind(channel)
        .execute(db)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Oublie le message du panneau (retiré d'un salon devenu visible de tous).
pub async fn clear_panel_message(db: &SqlitePool, guild: &str) -> Result<()> {
    sqlx::query(r#"UPDATE "WikiConfig" SET "panelMessageId" = NULL WHERE "guildId" = ?"#)
        .bind(guild)
        .execute(db)
        .await?;
    Ok(())
}

/// Serveurs qui ont un panneau.
pub async fn guilds_with_panel(db: &SqlitePool) -> Result<Vec<String>> {
    let rows: Vec<(String,)> =
        sqlx::query_as(r#"SELECT "guildId" FROM "WikiConfig" WHERE "channelId" IS NOT NULL"#).fetch_all(db).await?;
    Ok(rows.into_iter().map(|(guild,)| guild).collect())
}

/// Ce que le bot sait du salon demandé à `/config wiki salon:`, lu dans le cache.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelCheck {
    pub channel: String,
    /// Droit qui manque au bot pour publier, rédigé.
    pub bot_problem: Option<String>,
    /// @everyone voit le salon.
    pub everyone_sees: bool,
    /// Niveau réglé de `encyclopedie.consulter`.
    pub consult: Level,
}

/// Ce que fait `/config wiki`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    /// Afficher le réglage (rien d'écrit, rien de journalisé).
    Show,
    /// Refuser sans rien écrire.
    Refuse(String),
    /// Plus de panneau ; `old` : (salon, message) du panneau à retirer.
    Stop { old: Option<(String, String)> },
    /// Régler le salon et publier ; `old` : panneau d'un autre salon à retirer.
    Set { channel: String, old: Option<(String, String)>, warning: Option<String> },
}

/// Décide de `/config wiki`. Comme le panneau des classements, il n'est
/// jamais publié dans un salon que tout le serveur voit : l'encyclopédie est
/// réservée au clan (`encyclopedie.consulter`).
pub fn plan(before: &WikiConfig, salon: Option<&ChannelCheck>, stop: bool) -> Plan {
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
                Plan::Refuse(crate::modules::stats::config::PUBLIC_CHANNEL.to_owned())
            } else {
                let warning = (check.consult > Level::Membre).then(|| {
                    format!(
                        "`encyclopedie.consulter` est réservé {} : le panneau reste visible de tous ceux qui voient \
                         ce salon.",
                        check.consult.who()
                    )
                });
                Plan::Set { channel: check.channel.clone(), old: panel(Some(&check.channel)), warning }
            }
        }
    }
}

/// Ce qui bloque le panneau : droits manquants, puis visibilité du salon.
pub fn blocker(rights: Option<Problem>, everyone_sees: bool) -> Option<Blocker> {
    crate::modules::stats::config::blocker(rights, everyone_sees)
}

/// Contrôle « Lecture de ROB RUN Wiki ». La lecture est globale : rien à
/// régler, le bot réessaie tout seul. L'état part de la dernière lecture
/// réussie des deux index ; des pages illisibles ne sont qu'un avertissement
/// (résumé court, l'erreur complète est dans les journaux). Bloquant seulement
/// si ce serveur a un panneau et que les index ne se lisent plus depuis trois jours.
pub fn sync_check(sync: &SyncState, targets: usize, panel_set: bool, now: DbTime) -> Check {
    const LABEL: &str = "Lecture de ROB RUN Wiki";
    if sync.last_attempt_at.is_none() {
        let detail = "Première lecture quelques minutes après le démarrage du bot.".to_owned();
        return Check { label: LABEL.to_owned(), ok: true, detail: Some(detail), fix: None };
    }
    let mut detail = match sync.last_index_at {
        Some(at) => format!("Wiki : dernière lecture réussie le {} ({targets} cible(s))", format_date_label(at)),
        None => "Wiki : aucune lecture réussie".to_owned(),
    };
    if let Some(error) = &sync.last_error {
        detail.push_str(&format!(" · {error}"));
    }
    detail.push('.');
    let stale = sync.last_index_at.is_none_or(|at| now.unix() - at.unix() >= STALE_AFTER);
    if stale {
        detail.push_str(" Le bot réessaie tout seul.");
    }
    Check { label: LABEL.to_owned(), ok: !(panel_set && stale), detail: Some(detail), fix: None }
}

/// État pour `/config etat` et le site : la lecture du wiki, puis le panneau
/// (facultatif ; réglé, il doit pouvoir être publié).
pub fn status(
    config: &WikiConfig,
    channel: Probe,
    blocked: Option<String>,
    sync: &SyncState,
    targets: usize,
    now: DbTime,
) -> ModuleStatus {
    const LABEL: &str = "Salon du panneau du matériel";
    const FIX: &str = "/config wiki salon:#…";
    let state = channel(config.channel_id.as_deref());
    let panel = match (state, blocked) {
        (Some(Ok(())), Some(problem)) => required(LABEL, false, Some(problem), FIX),
        (state, _) => optional_ref(LABEL, state, "Pas de panneau permanent : `/encyclopedie wiki` suffit.", FIX),
    };
    module("wiki", "ROB RUN Wiki", true, vec![sync_check(sync, targets, config.channel_id.is_some(), now), panel])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::status::Status;
    use crate::util::time::utc;

    #[tokio::test]
    async fn the_panel_channel_is_kept_per_guild_and_stopping_forgets_it() {
        let (db, dir) = crate::modules::wiki::service::tests::temp_db().await;
        assert_eq!(get(&db, "g1").await.unwrap(), WikiConfig::default());
        set_channel(&db, "g1", Some("10"), DbTime::now()).await.unwrap();
        assert!(set_panel_message(&db, "g1", "10", "99").await.unwrap());
        let same = set_channel(&db, "g1", Some("10"), DbTime::now()).await.unwrap();
        assert_eq!(same.panel_message_id.as_deref(), Some("99"), "même salon : le panneau reste");
        let moved = set_channel(&db, "g1", Some("11"), DbTime::now()).await.unwrap();
        assert_eq!((moved.channel_id.as_deref(), moved.panel_message_id), (Some("11"), None));
        assert!(!set_panel_message(&db, "g1", "10", "97").await.unwrap(), "ancien salon : message oublié");
        set_channel(&db, "g2", Some("20"), DbTime::now()).await.unwrap();
        assert_eq!(guilds_with_panel(&db).await.unwrap().len(), 2);
        assert!(set_panel_message(&db, "g1", "11", "98").await.unwrap());
        clear_panel_message(&db, "g1").await.unwrap();
        assert_eq!(get(&db, "g1").await.unwrap().panel_message_id, None);
        assert_eq!(set_channel(&db, "g1", None, DbTime::now()).await.unwrap(), WikiConfig::default());
        assert_eq!(guilds_with_panel(&db).await.unwrap(), ["g2"]);
        assert_eq!(get(&db, "g2").await.unwrap().channel_id.as_deref(), Some("20"), "borné au serveur");
        std::fs::remove_dir_all(dir).ok();
    }

    fn check(channel: &str) -> ChannelCheck {
        ChannelCheck { channel: channel.to_owned(), bot_problem: None, everyone_sees: false, consult: Level::Membre }
    }

    #[test]
    fn config_wiki_refuses_a_public_channel_and_moves_the_panel() {
        let before = WikiConfig { channel_id: Some("10".into()), panel_message_id: Some("99".into()) };
        assert_eq!(plan(&before, None, false), Plan::Show);
        assert!(matches!(plan(&before, Some(&check("11")), true), Plan::Refuse(text) if text.contains("pas les deux")));
        assert_eq!(plan(&before, None, true), Plan::Stop { old: Some(("10".into(), "99".into())) });
        let public = ChannelCheck { everyone_sees: true, ..check("11") };
        assert!(matches!(plan(&before, Some(&public), false), Plan::Refuse(text) if text.contains("réservé au clan")));
        let mute = ChannelCheck { bot_problem: Some("Il manque « Voir le salon ».".into()), ..check("11") };
        assert!(matches!(plan(&before, Some(&mute), false), Plan::Refuse(text) if text.contains("Voir le salon")));
        assert_eq!(
            plan(&before, Some(&check("11")), false),
            Plan::Set { channel: "11".into(), old: Some(("10".into(), "99".into())), warning: None }
        );
        assert_eq!(
            plan(&before, Some(&check("10")), false),
            Plan::Set { channel: "10".into(), old: None, warning: None },
            "même salon : réédité, pas retiré"
        );
        let raised = ChannelCheck { consult: Level::Grade, ..check("11") };
        let Plan::Set { warning: Some(warning), .. } = plan(&before, Some(&raised), false) else {
            panic!("avertissement attendu");
        };
        assert!(warning.contains("encyclopedie.consulter"), "{warning}");
    }

    #[test]
    fn the_status_says_when_the_indexes_were_last_read() {
        let now = utc(2026, 12, 6, 12, 0, 0);
        let never = sync_check(&SyncState::default(), 0, true, now);
        assert!(never.ok && never.detail.as_deref().unwrap().contains("Première lecture"));
        let read = SyncState {
            last_attempt_at: Some(utc(2026, 12, 6, 4, 0, 0)),
            last_index_at: Some(utc(2026, 12, 6, 4, 0, 0)),
            ..SyncState::default()
        };
        let ok = sync_check(&read, 28, true, now);
        assert!(ok.ok);
        assert_eq!(ok.detail.as_deref(), Some("Wiki : dernière lecture réussie le 06/12/2026 05:00 (28 cible(s))."));
        let partial = SyncState {
            last_attempt_at: Some(utc(2026, 12, 6, 10, 0, 0)),
            last_index_at: Some(utc(2026, 12, 6, 10, 0, 0)),
            last_error: Some("2 page(s) illisible(s) : Test Bank, Test Vault".into()),
            ..SyncState::default()
        };
        let warned = sync_check(&partial, 28, true, now);
        assert!(warned.ok, "pages illisibles : un avertissement, pas un blocage");
        assert_eq!(
            warned.detail.as_deref(),
            Some(
                "Wiki : dernière lecture réussie le 06/12/2026 11:00 (28 cible(s)) · 2 page(s) illisible(s) : \
                 Test Bank, Test Vault."
            )
        );
        let down = SyncState {
            last_attempt_at: Some(utc(2026, 12, 10, 10, 0, 0)),
            last_error: Some("index illisibles".into()),
            ..read.clone()
        };
        let stale = sync_check(&down, 28, true, utc(2026, 12, 10, 12, 0, 0));
        assert!(!stale.ok, "panneau réglé, index illisibles depuis plus de trois jours");
        assert_eq!(stale.fix, None, "rien à régler : le bot réessaie");
        assert!(stale.detail.unwrap().ends_with("· index illisibles. Le bot réessaie tout seul."));
        assert!(sync_check(&down, 28, false, utc(2026, 12, 10, 12, 0, 0)).ok, "sans panneau : pas bloquant");
        assert!(sync_check(&down, 28, true, utc(2026, 12, 8, 12, 0, 0)).ok, "moins de trois jours");

        let probe = |id: Option<&str>| id.map(|_| Ok(()));
        let module = status(&WikiConfig::default(), &probe, None, &read, 28, now);
        assert_eq!((module.key.as_str(), module.status), ("wiki", Status::Ok));
        assert_eq!(module.checks[1].fix.as_deref(), Some("/config wiki salon:#…"));
        let set = WikiConfig { channel_id: Some("1".into()), panel_message_id: None };
        let blocked = status(&set, &probe, Some("il me manque « Intégrer des liens »".into()), &read, 28, now);
        assert_eq!(blocked.status, Status::Incomplete);
    }
}
