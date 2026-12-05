//! Assistant d'installation (`/config installer`) : propose les rôles des
//! rangs, les catégories, les salons et les panneaux du clan. Chaque élément
//! peut être décoché ou rattaché à un rôle ou salon existant ; « Installer »
//! crée ce qui manque, règle les modules et publie les panneaux.
//!
//! Le plan en cours vit en mémoire, par serveur et par personne : après un
//! redémarrage du bot, il suffit de relancer la commande.

pub mod plan;

use crate::{
    context::Ctx,
    discord::{
        components::{self, ButtonExt as _, select_option, string_select},
        interaction::{GUILD_ONLY, Ix, MANAGE_GUILD_ONLY, Reply},
    },
    modules::{
        audit::{self, Action, Entry},
        cycle, equipes,
        permissions::service::{self as permissions, Rank},
        steam, vocaux,
    },
    util::{ids::CustomId, ids::encode_custom_id, time::DbTime},
};
use anyhow::Result;
use plan::{Choice, Existing, Kind, Plan, SPECS, spec_of};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};
use twilight_model::{
    application::interaction::message_component::MessageComponentInteractionData,
    channel::{
        ChannelType,
        message::{
            Component,
            component::{ButtonStyle, SelectMenu, SelectMenuType},
        },
    },
    guild::Permissions,
    id::{Id, marker::GuildMarker},
};
use twilight_util::builder::command::SubCommandBuilder;

pub const NAMESPACE: &str = "installer";
/// Un plan oublié au-delà de ce délai.
const SESSION_TTL: Duration = Duration::from_secs(30 * 60);

type SessionKey = (String, String);
static SESSIONS: LazyLock<Mutex<HashMap<SessionKey, (Plan, Instant)>>> = LazyLock::new(Mutex::default);

fn sessions() -> std::sync::MutexGuard<'static, HashMap<SessionKey, (Plan, Instant)>> {
    SESSIONS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn session_key(ix: &Ix, guild_id: Id<GuildMarker>) -> SessionKey {
    (guild_id.to_string(), ix.user_id().to_string())
}

fn save(key: SessionKey, plan: Plan) {
    let mut all = sessions();
    all.retain(|_, (_, at)| at.elapsed() < SESSION_TTL);
    all.insert(key, (plan, Instant::now()));
}

fn load(key: &SessionKey) -> Option<Plan> {
    sessions().get(key).filter(|(_, at)| at.elapsed() < SESSION_TTL).map(|(plan, _)| plan.clone())
}

pub fn config_subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new("installer", "Assistant : crée ou rattache rôles, salons et panneaux du clan")
}

fn custom_id(action: &str, payload: Option<&str>) -> String {
    encode_custom_id(NAMESPACE, action, "plan", payload)
}

/// Rôles et salons du serveur, d'après le cache.
fn existing(ctx: &Ctx, guild_id: Id<GuildMarker>) -> Vec<Existing> {
    let mut found = Vec::new();
    if let Some(roles) = ctx.cache.guild_roles(guild_id) {
        for id in roles.iter().filter(|id| id.get() != guild_id.get()) {
            if let Some(role) = ctx.cache.role(*id) {
                found.push(Existing { id: id.to_string(), kind: Kind::Role, name: role.name.clone() });
            }
        }
    }
    if let Some(channels) = ctx.cache.guild_channels(guild_id) {
        for id in channels.iter() {
            let Some(channel) = ctx.cache.channel(*id) else { continue };
            let kind = match channel.kind {
                ChannelType::GuildCategory => Kind::Category,
                ChannelType::GuildText => Kind::Text,
                ChannelType::GuildVoice => Kind::Voice,
                _ => continue,
            };
            found.push(Existing { id: id.to_string(), kind, name: channel.name.clone().unwrap_or_default() });
        }
    }
    found
}

/// Réglages déjà en place, par élément du plan.
async fn configured(ctx: &Ctx, guild: &str) -> Result<HashMap<&'static str, String>> {
    let roles = permissions::roles(&ctx.db, guild).await?;
    let cycle = cycle::config::get(&ctx.db, guild).await?;
    let steam = steam::store::config(&ctx.db, guild).await?;
    let teams = equipes::config::get(&ctx.db, guild).await?;
    let voice = vocaux::service::config(&ctx.db, guild).await?;
    let pairs = [
        ("role_membre", roles.member),
        ("role_lieutenant", roles.grade),
        ("role_lead", roles.lead),
        ("serveur", cycle.panel_channel_id),
        ("annonces", cycle.announce_channel_id),
        ("en_jeu", steam.presence_channel_id),
        ("liaison", steam.link_channel_id),
        ("equipes", teams.panel_channel_id),
        ("cat_vocaux_equipe", teams.voice_category_id),
        ("cat_vocaux", voice.category_id),
        ("entree", voice.hub_channel_id),
    ];
    Ok(pairs.into_iter().filter_map(|(key, id)| Some((key, id?))).collect())
}

/// Écran principal : récapitulatif, cases à cocher, rattachement, installer.
fn view(plan: &Plan) -> Reply {
    let mut text = String::from("## 🧰 Assistant d'installation\n");
    text.push_str(&plan.summary().join("\n"));
    text.push_str(
        "\n\nDécoche ce que tu ne veux pas, rattache un élément à un rôle ou salon existant, puis **Installer**. \
         Rien n'est créé avant.",
    );
    let options: Vec<_> = SPECS
        .iter()
        .map(|spec| {
            let mut option = select_option(format!("{} — {}", spec.name, spec.purpose), spec.key);
            option.default = plan.choice(spec.key).is_some_and(|c| *c != Choice::Skip);
            option
        })
        .collect();
    let mut check = string_select(custom_id("check", None), "Éléments à installer", options);
    check.min_values = Some(0);
    check.max_values = Some(SPECS.len() as u8);
    let attach_options =
        SPECS.iter().map(|spec| select_option(format!("{} — {}", spec.name, spec.purpose), spec.key)).collect();
    let attach = string_select(custom_id("attach", None), "Rattacher un élément à l'existant…", attach_options);
    let buttons = vec![
        Component::Button(
            components::button(custom_id("install", None), "Installer", ButtonStyle::Success).with_emoji("🧰"),
        ),
        Component::Button(components::button(custom_id("cancel", None), "Annuler", ButtonStyle::Secondary)),
    ];
    Reply::ephemeral(text).with_components(vec![
        components::row(vec![Component::SelectMenu(check)]),
        components::row(vec![Component::SelectMenu(attach)]),
        components::row(buttons),
    ])
}

/// Écran de rattachement : choisir le rôle ou le salon existant.
fn attach_view(key: &str) -> Option<Reply> {
    let spec = spec_of(key)?;
    let (kind, types, what) = match spec.kind {
        Kind::Role => (SelectMenuType::Role, None, "le rôle"),
        Kind::Category => (SelectMenuType::Channel, Some(vec![ChannelType::GuildCategory]), "la catégorie"),
        Kind::Text => (SelectMenuType::Channel, Some(vec![ChannelType::GuildText]), "le salon"),
        Kind::Voice => (SelectMenuType::Channel, Some(vec![ChannelType::GuildVoice]), "le salon vocal"),
    };
    let select = SelectMenu {
        id: None,
        channel_types: types,
        custom_id: custom_id("attach-to", Some(spec.key)),
        default_values: None,
        disabled: false,
        kind,
        max_values: None,
        min_values: None,
        options: None,
        placeholder: Some(format!("Choisis {what} existant")),
        required: None,
    };
    let back = components::button(custom_id("back", None), "Retour", ButtonStyle::Secondary);
    Some(
        Reply::ephemeral(format!("Rattacher **{}** ({}) à {what} existant :", spec.name, spec.purpose))
            .with_components(vec![
                components::row(vec![Component::SelectMenu(select)]),
                components::row(vec![Component::Button(back)]),
            ]),
    )
}

/// `/config installer`.
pub async fn command(ix: &Ix) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    if !ix.has_permission(Permissions::MANAGE_GUILD) {
        return ix.reply(Reply::ephemeral(MANAGE_GUILD_ONLY)).await;
    }
    let configured = configured(&ix.ctx, &guild_id.to_string()).await?;
    let plan = Plan::propose(&existing(&ix.ctx, guild_id), &|key| configured.get(key).cloned());
    save(session_key(ix, guild_id), plan.clone());
    ix.reply(view(&plan)).await
}

/// Composants de l'assistant.
pub async fn component(ix: &Ix, custom_id: &CustomId<'_>, data: &MessageComponentInteractionData) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return Ok(());
    };
    if !ix.has_permission(Permissions::MANAGE_GUILD) {
        return ix.reply(Reply::ephemeral(MANAGE_GUILD_ONLY)).await;
    }
    let key = session_key(ix, guild_id);
    let Some(mut plan) = load(&key) else {
        return ix.update(Reply::ephemeral("Assistant expiré : relance `/config installer`.")).await;
    };
    match custom_id.action {
        "check" => {
            plan.check(&data.values);
            save(key, plan.clone());
            ix.update(view(&plan)).await
        }
        "attach" => match data.values.first().and_then(|key| attach_view(key)) {
            Some(reply) => ix.update(reply).await,
            None => ix.update(view(&plan)).await,
        },
        "attach-to" => {
            if let (Some(item), Some(id)) = (custom_id.payload, data.values.first()) {
                plan.attach(item, id.clone());
                save(key, plan.clone());
            }
            ix.update(view(&plan)).await
        }
        "back" => ix.update(view(&plan)).await,
        "cancel" => {
            sessions().remove(&key);
            ix.update(Reply::ephemeral("Assistant annulé : rien n'a été créé.")).await
        }
        "install" => {
            sessions().remove(&key);
            ix.defer_update().await?;
            let report = install(&ix.ctx, guild_id, &plan).await;
            audit::record(ix, Entry::new(Action::Config, None, format!("**installer** — {}", report.summary()))).await;
            ix.edit(Reply::ephemeral(report.message())).await
        }
        _ => Ok(()),
    }
}

/// Résultat de l'installation.
#[derive(Default)]
struct Report {
    created: Vec<String>,
    problems: Vec<String>,
}

impl Report {
    fn summary(&self) -> String {
        let mut text = if self.created.is_empty() {
            "rien créé".to_owned()
        } else {
            format!("créés : {}", self.created.join(", "))
        };
        if !self.problems.is_empty() {
            text.push_str(&format!(" ; {} problème(s)", self.problems.len()));
        }
        text
    }

    fn message(&self) -> String {
        let mut text = String::from("## 🧰 Installation terminée\n");
        if self.created.is_empty() {
            text.push_str("Rien à créer : les éléments existants sont rattachés.\n");
        } else {
            text.push_str(&format!("Créés : {}.\n", self.created.join(", ")));
        }
        if self.problems.is_empty() {
            text.push_str("Réglages enregistrés et panneaux publiés.");
        }
        for problem in &self.problems {
            text.push_str(&format!("\n⚠️ {problem}"));
        }
        text.push_str("\n\nFais le point avec `/config etat`.");
        crate::util::format::truncate(&text, 1900)
    }
}

/// Crée ce qui manque, règle les modules, publie les panneaux. Ne s'interrompt jamais : une erreur
/// devient un problème du rapport, pour que les créations déjà faites soient journalisées.
async fn install(ctx: &Ctx, guild_id: Id<GuildMarker>, plan: &Plan) -> Report {
    let guild = guild_id.to_string();
    let mut report = Report::default();
    let mut ids: HashMap<&'static str, String> = HashMap::new();
    for spec in SPECS {
        match plan.choice(spec.key) {
            Some(Choice::Attach(id)) => {
                ids.insert(spec.key, id.clone());
            }
            Some(Choice::Create) => {
                let parent = plan.parent_of(spec.key, &|key| ids.get(key).cloned());
                match create(ctx, guild_id, spec.kind, spec.name, parent.as_deref()).await {
                    Ok(id) => {
                        ids.insert(spec.key, id);
                        report.created.push(spec.name.to_owned());
                    }
                    Err(error) => {
                        tracing::warn!(?error, %guild, item = spec.key, "installation : création impossible");
                        report.problems.push(format!(
                            "« {} » n'a pas pu être créé : il faut au bot « Gérer les rôles » et « Gérer les salons ».",
                            spec.name
                        ));
                    }
                }
            }
            Some(Choice::Skip) | None => {}
        }
    }
    if let Err(error) = configure(ctx, &guild, &ids, &mut report).await {
        tracing::warn!(?error, %guild, "installation : réglages");
        report.problems.push(
            "Les réglages n'ont pas tous été enregistrés : relance `/config installer` ou règle le reste avec `/config`."
                .to_owned(),
        );
    }
    report
}

/// Règle les modules avec les éléments créés ou rattachés.
async fn configure(ctx: &Ctx, guild: &str, ids: &HashMap<&'static str, String>, report: &mut Report) -> Result<()> {
    let guild = guild.to_owned();
    let id = |key: &str| ids.get(key).cloned();

    // Rangs.
    if let Some(role) = id("role_membre") {
        permissions::set_member_role(&ctx.db, &guild, Some(&role)).await?;
    }
    if let Some(role) = id("role_lieutenant") {
        permissions::set_rank_role(&ctx.db, &guild, Rank::Grade, Some(&role)).await?;
    }
    if let Some(role) = id("role_lead") {
        permissions::set_rank_role(&ctx.db, &guild, Rank::Lead, Some(&role)).await?;
    }

    // Cycle.
    let changes = cycle::config::Changes {
        panel_channel_id: id("serveur"),
        announce_channel_id: id("annonces"),
        announce_role_id: None,
    };
    cycle::config::update(&ctx.db, &guild, &changes, DbTime::now()).await?;
    cycle::panel::refresh(ctx, &guild).await;

    // Steam.
    let mut steam_config = steam::store::config(&ctx.db, &guild).await?;
    if let Some(channel) = id("en_jeu").filter(|c| Some(c) != steam_config.presence_channel_id.as_ref()) {
        steam_config.presence_channel_id = Some(channel);
        steam_config.presence_message_id = None;
    }
    if let Some(channel) = id("liaison").filter(|c| Some(c) != steam_config.link_channel_id.as_ref()) {
        steam_config.link_channel_id = Some(channel);
        steam_config.link_message_id = None;
    }
    steam::store::save_config(&ctx.db, &guild, &steam_config).await?;
    if let Err(error) = steam::link_panel::publish(ctx, &guild).await {
        tracing::warn!(?error, %guild, "installation : panneau de liaison Steam");
        report.problems.push("Le panneau « Lier ton compte Steam » n'a pas pu être publié.".to_owned());
    }
    if let Err(error) = steam::panel::refresh(ctx, &guild, true).await {
        tracing::warn!(?error, %guild, "installation : panneau « Qui est en jeu »");
        report.problems.push("Le panneau « Qui est en jeu » n'a pas pu être publié.".to_owned());
    }

    // Équipes.
    let mut teams = equipes::config::get(&ctx.db, &guild).await?;
    set_teams(&mut teams, id("equipes"), id("cat_vocaux_equipe"));
    equipes::config::set(&ctx.db, &guild, &teams).await?;
    equipes::panel::refresh(ctx, &guild).await;

    // Vocaux à la demande.
    let mut voice = vocaux::service::config(&ctx.db, &guild).await?;
    if let Some(hub) = id("entree") {
        voice.hub_channel_id = Some(hub);
    }
    if let Some(category) = id("cat_vocaux") {
        voice.category_id = Some(category);
    }
    vocaux::service::set_config(&ctx.db, &guild, &voice).await?;
    Ok(())
}

/// Salon du panneau et catégorie des vocaux d'équipe. Le salon du panneau sert aussi aux fils
/// d'équipe, sauf si un autre salon est déjà réglé pour eux (`/config equipes salon_fils`).
fn set_teams(teams: &mut equipes::config::TeamConfig, panel: Option<String>, category: Option<String>) {
    if let Some(channel) = panel {
        teams.thread_channel_id.get_or_insert_with(|| channel.clone());
        teams.panel_channel_id = Some(channel);
    }
    if let Some(category) = category {
        teams.voice_category_id = Some(category);
    }
}

/// Crée un rôle ou un salon et rend son identifiant.
async fn create(ctx: &Ctx, guild_id: Id<GuildMarker>, kind: Kind, name: &str, parent: Option<&str>) -> Result<String> {
    use twilight_http::request::AuditLogReason as _;
    const REASON: &str = "Assistant d'installation";
    if kind == Kind::Role {
        let role = ctx.http.create_role(guild_id).name(name).reason(REASON).await?.model().await?;
        return Ok(role.id.to_string());
    }
    let channel_type = match kind {
        Kind::Category => ChannelType::GuildCategory,
        Kind::Voice => ChannelType::GuildVoice,
        _ => ChannelType::GuildText,
    };
    let mut request = ctx.http.create_guild_channel(guild_id, name).kind(channel_type);
    if let Some(parent) = parent.and_then(|id| id.parse().ok()) {
        request = request.parent_id(parent);
    }
    let channel = request.reason(REASON).await?.model().await?;
    Ok(channel.id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_channel_already_set_is_kept() {
        let mut teams = equipes::config::TeamConfig::default();
        set_teams(&mut teams, Some("10".into()), Some("20".into()));
        assert_eq!(teams.panel_channel_id.as_deref(), Some("10"));
        assert_eq!(teams.thread_channel_id.as_deref(), Some("10"), "par défaut, le salon du panneau");
        assert_eq!(teams.voice_category_id.as_deref(), Some("20"));

        teams.thread_channel_id = Some("11".into());
        set_teams(&mut teams, Some("12".into()), None);
        assert_eq!(teams.panel_channel_id.as_deref(), Some("12"));
        assert_eq!(teams.thread_channel_id.as_deref(), Some("11"), "le salon des fils réglé reste");
        assert_eq!(teams.voice_category_id.as_deref(), Some("20"), "rien de décoché n'est effacé");
    }

    #[test]
    fn a_report_with_problems_does_not_claim_success() {
        let report = Report { created: vec!["Lead".into()], problems: vec!["Réglages incomplets".into()] };
        assert!(!report.message().contains("Réglages enregistrés"));
        assert!(report.message().contains("⚠️ Réglages incomplets"));
        assert_eq!(report.summary(), "créés : Lead ; 1 problème(s)");
    }

    #[test]
    fn the_wizard_screens_stay_within_discord_limits() {
        let plan = Plan::propose(&[], &|_| None);
        let reply = view(&plan);
        assert!(reply.message.content.as_deref().unwrap_or_default().chars().count() <= 2000);
        assert!(reply.message.components.len() <= 5);
        for spec in SPECS {
            let label = format!("{} — {}", spec.name, spec.purpose);
            assert!(label.chars().count() <= 100, "{label}");
            assert!(custom_id("attach-to", Some(spec.key)).len() <= 100);
            assert!(attach_view(spec.key).is_some());
        }
        assert!(config_subcommand().build().description.chars().count() <= 100);
    }
}
