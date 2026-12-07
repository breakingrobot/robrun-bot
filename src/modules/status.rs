//! État de la configuration : pour chaque module, ce qui est réglé, ce qui
//! manque et la commande Discord pour le corriger. Affiché par `/config etat`
//! et servi au site (`ConfigStatus` côté TypeScript).

use crate::{
    context::Ctx,
    discord::{
        embed::{EmbedBuilder, footer},
        interaction::{GUILD_ONLY, Ix, MANAGE_GUILD_ONLY, Reply},
        messages::parse_id,
    },
    modules::permissions,
    util::format::{field, truncate},
};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use twilight_model::{
    guild::Permissions,
    id::{
        Id,
        marker::{ChannelMarker, GuildMarker, RoleMarker},
    },
};
use twilight_util::builder::command::SubCommandBuilder;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Prêt.
    Ok,
    /// Il manque quelque chose.
    Incomplete,
    /// Module non utilisé.
    Off,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub label: String,
    pub ok: bool,
    pub detail: Option<String>,
    /// Commande Discord pour corriger.
    pub fix: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleStatus {
    pub key: String,
    pub label: String,
    pub status: Status,
    pub checks: Vec<Check>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigStatus {
    pub modules: Vec<ModuleStatus>,
}

/// Réglage requis : manquant, il rend le module incomplet.
pub(crate) fn required(label: &str, ok: bool, detail: Option<String>, fix: &str) -> Check {
    Check { label: label.to_owned(), ok, detail, fix: (!ok).then(|| fix.to_owned()) }
}

/// Réglage facultatif : toujours « ok », la commande est indiquée s'il n'est pas fait.
pub(crate) fn optional(label: &str, set: bool, unset_detail: &str, fix: &str) -> Check {
    Check {
        label: label.to_owned(),
        ok: true,
        detail: (!set).then(|| unset_detail.to_owned()),
        fix: (!set).then(|| fix.to_owned()),
    }
}

/// Module : désactivé s'il n'est pas utilisé, sinon prêt si tous les contrôles passent.
pub(crate) fn module(key: &str, label: &str, used: bool, checks: Vec<Check>) -> ModuleStatus {
    let status = if !used {
        Status::Off
    } else if checks.iter().all(|c| c.ok) {
        Status::Ok
    } else {
        Status::Incomplete
    };
    ModuleStatus { key: key.to_owned(), label: label.to_owned(), status, checks }
}

/// Un salon réglé : existe-t-il encore ? `None` : pas réglé.
pub(crate) fn channel_state(ctx: &Ctx, id: Option<&str>) -> Option<Result<(), String>> {
    let id = id?;
    Some(match parse_id::<ChannelMarker>(id) {
        Some(channel) if ctx.cache.channel(channel).is_some() => Ok(()),
        _ => Err(format!("Salon <#{id}> introuvable (supprimé, ou invisible pour le bot).")),
    })
}

pub(crate) fn role_state(ctx: &Ctx, id: Option<&str>) -> Option<Result<(), String>> {
    let id = id?;
    Some(match parse_id::<RoleMarker>(id) {
        Some(role) if ctx.cache.role(role).is_some() => Ok(()),
        _ => Err(format!("Rôle {id} introuvable (supprimé ?).")),
    })
}

/// Contrôle d'un salon ou d'un rôle requis.
pub(crate) fn required_ref(label: &str, state: Option<Result<(), String>>, missing: &str, fix: &str) -> Check {
    match state {
        Some(Ok(())) => required(label, true, None, fix),
        Some(Err(detail)) => required(label, false, Some(detail), fix),
        None => required(label, false, Some(missing.to_owned()), fix),
    }
}

/// Contrôle d'un salon ou d'un rôle facultatif : en erreur seulement s'il est réglé mais introuvable.
pub(crate) fn optional_ref(label: &str, state: Option<Result<(), String>>, unset: &str, fix: &str) -> Check {
    match state {
        Some(Ok(())) => optional(label, true, unset, fix),
        Some(Err(detail)) => required(label, false, Some(detail), fix),
        None => optional(label, false, unset, fix),
    }
}

pub async fn config_status(ctx: &Ctx, guild_id: Id<GuildMarker>) -> Result<ConfigStatus> {
    let guild = guild_id.to_string();
    let db = &ctx.db;
    let mut modules = Vec::new();
    // Journal du staff.
    let audit: Option<(Option<String>,)> =
        sqlx::query_as(r#"SELECT "auditChannelId" FROM "GuildSettings" WHERE "guildId" = ?"#)
            .bind(&guild)
            .fetch_optional(db)
            .await?;
    let audit = audit.and_then(|(channel,)| channel);
    modules.push(module(
        "journal",
        "Journal du staff",
        audit.is_some(),
        vec![optional_ref(
            "Salon du journal",
            channel_state(ctx, audit.as_deref()),
            "Journal consultable sur le site seulement.",
            "/config journal salon:#…",
        )],
    ));

    // Permissions : toujours en service. Le rôle membre est le passage obligé.
    let roles = permissions::service::roles(db, &guild).await?;
    modules.push(module(
        "permissions",
        "Permissions",
        true,
        vec![
            required_ref(
                "Rôle membre",
                role_state(ctx, roles.member.as_deref()),
                "Indispensable : sans rôle membre, seuls les Lieutenants et Leads peuvent utiliser le bot, et rien n'est enregistré pour les autres.",
                "/config permission role_membre:@…",
            ),
            required_ref(
                "Rôle Lieutenant",
                role_state(ctx, roles.grade.as_deref()),
                "Seuls « Gérer les messages » et « Gérer le serveur » comptent comme Lieutenants.",
                "/config permission role_lieutenant:@…",
            ),
            optional_ref(
                "Rôle Lead",
                role_state(ctx, roles.lead.as_deref()),
                "Personne n'a le niveau lead.",
                "/config permission role_lead:@…",
            ),
        ],
    ));

    // Lot 1 : cycle, Steam, équipes, vocaux.
    let channel = |id: Option<&str>| channel_state(ctx, id);
    let role = |id: Option<&str>| role_state(ctx, id);
    let deployment = super::status_lot1::Deployment {
        steam_key: ctx.config.steam_api_key.is_some(),
        site: crate::web::auth::enabled(ctx),
    };
    modules.push(super::status_lot1::cycle(&crate::modules::cycle::config::get(db, &guild).await?, &channel, &role));
    modules.push(super::status_lot1::steam(
        &crate::modules::steam::store::config(db, &guild).await?,
        deployment,
        &channel,
    ));
    modules.push(super::status_lot1::equipes(&crate::modules::equipes::config::get(db, &guild).await?, &channel));
    modules.push(super::status_lot1::vocaux(&crate::modules::vocaux::service::config(db, &guild).await?, &channel));
    // Lot 2 : ops, alerte raid.
    modules.push(super::status_lot2::ops(&crate::modules::ops::config::get(db, &guild).await?, &channel));
    let raid = crate::modules::raid::config::get(db, &guild).await?;
    let defense_refusal = match raid.defense_role_id.as_deref() {
        Some(id) => crate::modules::raid::config::role_refusal(ctx, guild_id, id).await?,
        None => None,
    };
    modules.push(super::status_lot2::raid(&raid, &channel, &role, defense_refusal.as_deref()));
    modules.push(crate::modules::cibles::config::status(
        &crate::modules::cibles::config::get(db, &guild).await?,
        &channel,
    ));
    modules.push(super::status_lot2::minuteurs(&crate::modules::minuteurs::config::get(db, &guild).await?, &channel));
    // Recherche de mates : son salon, et la catégorie des vocaux à la demande pour les vocaux de groupe.
    let voice_category = crate::modules::vocaux::service::config(db, &guild).await?.category_id;
    modules.push(crate::modules::mates::config::status(
        &crate::modules::mates::config::get(db, &guild).await?,
        voice_category.as_deref(),
        &channel,
    ));
    // Lot 3 : bons plans.
    modules.push(crate::modules::bonsplans::config::status(
        &crate::modules::bonsplans::config::get(db, &guild).await?,
        &channel,
    ));
    // Lot 3 : annonces.
    modules.push(super::annonces::status(&super::annonces::config::get(db, &guild).await?, &channel));
    // Accueil : messages de bienvenue et de départ.
    let post = |what: &str, id: &str, needed| crate::discord::rights::check(ctx, what, id, needed, false);
    modules.push(super::accueil::status(&super::accueil::service::get(db, &guild).await?, &channel, &post));
    // Panneaux d'information : règlement, aide, recrutement.
    let accept_role = super::infos::service::accept_role(db, &guild).await?;
    let accept_refusal = match &accept_role {
        Some(id) => super::infos::config::role_refusal(ctx, guild_id, id).await?,
        None => None,
    };
    modules.push(super::infos::config::status(
        &super::infos::service::all(db, &guild).await?,
        accept_role.as_deref(),
        &channel,
        &role,
        accept_refusal.as_deref(),
        ctx.modmail.is_some(),
        &|panel| super::infos::publish::problem(ctx, panel),
    ));
    // Stats : panneau des classements, et les droits du bot dans son salon.
    let stats = super::stats::config::get(db, &guild).await?;
    let stats_blocked = stats
        .channel_id
        .as_deref()
        .and_then(parse_id)
        .filter(|id| ctx.cache.channel(*id).is_some())
        .and_then(|id| super::stats::panel::blocker(ctx, guild_id, id, stats.panel_message_id.is_some()))
        .map(|blocker| blocker.short());
    modules.push(super::stats::config::status(&stats, &channel, stats_blocked));
    // ROB RUN Wiki : lecture (globale) et panneau du matériel du serveur.
    let wiki = super::wiki::config::get(db, &guild).await?;
    // Panneau pas encore en Components V2 : il faut aussi pouvoir le republier.
    let wiki_stored = super::wiki::panel::stored(&guild, wiki.panel_message_id.as_deref());
    let wiki_blocked = wiki
        .channel_id
        .as_deref()
        .and_then(parse_id)
        .filter(|id| ctx.cache.channel(*id).is_some())
        .and_then(|id| super::wiki::panel::blocker(ctx, guild_id, id, wiki_stored))
        .map(|blocker| blocker.short());
    let wiki_targets = super::wiki::service::targets(db).await?.len();
    let wiki_sync = super::wiki::service::sync_state(db).await?;
    let now = crate::util::time::DbTime::now();
    modules.push(super::wiki::config::status(&wiki, &channel, wiki_blocked, &wiki_sync, wiki_targets, now));

    // Tickets : seulement si le module est configuré.
    if let Some(modmail) = &ctx.modmail {
        let config = &modmail.config;
        let linked = config.main_server_ids.contains(&guild_id) || config.inbox_server_id == guild_id;
        let mut checks = vec![required(
            "Serveur relié au module ticket",
            linked,
            (!linked).then(|| "Ce serveur n'est ni un serveur principal ni le serveur des tickets.".to_owned()),
            "mainServerId / inboxServerId dans config.ini",
        )];
        if config.inbox_server_id == guild_id {
            checks.push(required(
                "Salon des logs",
                ctx.cache.channel(config.log_channel_id).is_some(),
                ctx.cache.channel(config.log_channel_id).is_none().then(|| "Salon des logs introuvable.".to_owned()),
                "logChannelId dans config.ini",
            ));
        }
        modules.push(module("tickets", "Tickets", linked, checks));
    }

    // Le rôle membre conditionne tout le reste : les permissions en premier.
    if let Some(index) = modules.iter().position(|m| m.key == "permissions") {
        let permissions = modules.remove(index);
        modules.insert(0, permissions);
    }
    Ok(ConfigStatus { modules })
}

/// `/config etat`.
pub fn config_subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new("etat", "État de la configuration de chaque module, et commandes pour la compléter")
}

fn status_icon(status: Status) -> &'static str {
    match status {
        Status::Ok => "✅",
        Status::Incomplete => "⚠️",
        Status::Off => "⚪",
    }
}

/// Champ d'un module : contrôles et commandes pour corriger.
fn module_field(module: &ModuleStatus) -> String {
    module
        .checks
        .iter()
        .map(|check| {
            let icon = if !check.ok {
                "❌"
            } else if check.detail.is_some() {
                "▫️"
            } else {
                "✅"
            };
            let mut line = format!("{icon} {}", check.label);
            if let Some(detail) = &check.detail {
                line.push_str(&format!(" — {detail}"));
            }
            if let Some(fix) = &check.fix
                && !fix.is_empty()
            {
                line.push_str(&format!(" · `{fix}`"));
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub async fn command(ix: &Ix) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    if !ix.has_permission(Permissions::MANAGE_GUILD) {
        return ix.reply(Reply::ephemeral(MANAGE_GUILD_ONLY)).await;
    }
    let status = config_status(&ix.ctx, guild_id).await?;
    let count = |s: Status| status.modules.iter().filter(|m| m.status == s).count();
    let description = format!(
        "✅ {} prêt(s) · ⚠️ {} incomplet(s) · ⚪ {} non utilisé(s)\n-# ▫️ : facultatif, non réglé.",
        count(Status::Ok),
        count(Status::Incomplete),
        count(Status::Off)
    );
    // Les modules à compléter d'abord.
    let mut modules: Vec<&ModuleStatus> = status.modules.iter().collect();
    modules.sort_by_key(|m| match m.status {
        Status::Incomplete => 0,
        Status::Ok => 1,
        Status::Off => 2,
    });
    let mut embed = EmbedBuilder::new().title("⚙️ État de la configuration").color(0x5865f2).description(description);
    // Un embed ne dépasse pas 6 000 caractères au total : 5 200 répartis entre les modules.
    let budget = (5200 / modules.len().max(1)).min(450);
    for module in modules {
        embed = embed.field(field(
            format!("{} {}", status_icon(module.status), module.label),
            truncate(&module_field(module), budget),
            false,
        ));
    }
    let embed = embed.footer(footer("Réglages : /config <module>")).build();
    ix.reply(Reply::embed(embed).hidden()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_status_follows_checks() {
        let ok = required("a", true, None, "/x");
        let missing = required("b", false, Some("manque".into()), "/y");
        let opt = optional("c", false, "facultatif", "/z");
        assert_eq!(module("k", "K", true, vec![ok.clone(), opt.clone()]).status, Status::Ok);
        assert_eq!(module("k", "K", true, vec![ok.clone(), missing.clone()]).status, Status::Incomplete);
        assert_eq!(module("k", "K", false, vec![missing.clone()]).status, Status::Off);
        assert_eq!(ok.fix, None);
        assert_eq!(missing.fix.as_deref(), Some("/y"));
        assert!(opt.ok && opt.fix.as_deref() == Some("/z"));
        let text = module_field(&module("k", "K", true, vec![ok, missing, opt]));
        assert_eq!(text, "✅ a\n❌ b — manque · `/y`\n▫️ c — facultatif · `/z`");
    }

    #[test]
    fn serializes_like_the_typescript_contract() {
        let status = ConfigStatus {
            modules: vec![module("equipes", "Équipes", true, vec![required("Salon", false, None, "/config equipe")])],
        };
        assert_eq!(
            serde_json::to_value(&status).unwrap(),
            serde_json::json!({ "modules": [{
                "key": "equipes", "label": "Équipes", "status": "incomplete",
                "checks": [{ "label": "Salon", "ok": false, "detail": null, "fix": "/config equipe" }]
            }] })
        );
    }
}
