//! `/raid` : lancer une alerte, déclarer la base de son équipe, voir les bases,
//! activer ou couper le rôle Défense, clore une alerte. Les mêmes actions
//! passent par le panneau et les boutons de chaque alerte (`interactions.rs`).

use super::{
    ATTACKER_MAX, COLONIES, COOLDOWN_MAX_MINUTES, HOURLY_LIMIT_MAX, Outcome,
    actions::{self, SpotForm},
    config, districts, publish,
    service::{self, Alert},
    views,
};
use crate::{
    discord::{
        interaction::{GUILD_ONLY, Ix, MANAGE_GUILD_ONLY, Reply, choice},
        options::Options,
    },
    modules::{
        audit::{self, Action, Entry},
        permissions::{self, Perm},
    },
    util::{
        format::{MESSAGE_LIMIT, truncate},
        time::{DbTime, format_date_label},
    },
};
use anyhow::Result;
use twilight_model::{
    application::{
        command::{Command, CommandType},
        interaction::InteractionContextType,
    },
    channel::ChannelType,
    guild::Permissions,
};
use twilight_util::builder::command::{
    BooleanBuilder, ChannelBuilder, CommandBuilder, IntegerBuilder, RoleBuilder, StringBuilder, SubCommandBuilder,
};

/// Alertes closes montrées par `/raid bases` (le site montre tout l'historique).
const HISTORY_SHOWN: i64 = 5;

pub fn definition() -> Command {
    let outcomes = Outcome::ALL.iter().map(|o| (o.label().to_owned(), o.code().to_owned()));
    CommandBuilder::new("raid", "Alerte raid : bases des équipes, alerte, défenseurs", CommandType::ChatInput)
        .contexts([InteractionContextType::Guild])
        .option(
            SubCommandBuilder::new("alerte", "Lance l'alerte : ta base est attaquée")
                .option(StringBuilder::new("base", "Base attaquée (défaut : celle de ton équipe)").autocomplete(true)),
        )
        .option(
            SubCommandBuilder::new("base", "Déclare ou corrige la base de ton équipe")
                .option(district_option("District tel qu'affiché en jeu, par exemple Fall Rock T2").required(true))
                .option(
                    IntegerBuilder::new("colonie", "Numéro de colonie (1 à 51)")
                        .required(true)
                        .min_value(1)
                        .max_value(COLONIES),
                )
                .option(tier_option("Niveau du district s'il est nouveau (sinon il est déjà connu)"))
                .option(
                    StringBuilder::new("equipe", "Équipe (si tu en as plusieurs ; staff : toute équipe)")
                        .autocomplete(true),
                ),
        )
        .option(SubCommandBuilder::new("bases", "Bases des équipes du cycle et alertes en cours"))
        .option(
            SubCommandBuilder::new("district", "Staff : corrige le nom ou le niveau d'un district, ou le retire")
                .option(district_option("District à corriger").required(true))
                .option(
                    StringBuilder::new("nom", "Nom corrigé ; celui d'un autre district les fusionne")
                        .max_length(districts::TYPED_MAX),
                )
                .option(tier_option("Niveau corrigé"))
                .option(BooleanBuilder::new("supprimer", "Oui : retire le district (s'il ne sert plus)")),
        )
        .option(SubCommandBuilder::new("defense", "Active ou coupe ton rôle Défense (être prévenu des raids)"))
        .option(
            SubCommandBuilder::new("clore", "Clôt une alerte avec son issue")
                .option(StringBuilder::new("alerte", "Alerte à clore").required(true).autocomplete(true))
                .option(StringBuilder::new("issue", "Issue du raid").required(true).choices(outcomes))
                .option(StringBuilder::new("attaquant", "Clan attaquant (facultatif)").max_length(ATTACKER_MAX as u16)),
        )
        .build()
}

/// Option du district, avec l'autocomplétion des districts connus du serveur.
pub fn district_option(description: &str) -> StringBuilder {
    StringBuilder::new("district", description).autocomplete(true).max_length(districts::TYPED_MAX)
}

/// Districts connus du serveur pour l'autocomplétion : libellé, et valeur
/// « Fall Rock T2 » (relue par `districts::parse`) ou identifiant (`by_id`).
pub async fn district_choices(db: &sqlx::SqlitePool, guild: &str, by_id: bool) -> Result<Vec<(String, String)>> {
    Ok(districts::service::list(db, guild)
        .await?
        .into_iter()
        .map(|entry| {
            let label = entry.district.label();
            let value = if by_id { entry.district.id } else { label.clone() };
            (label, value)
        })
        .collect())
}

/// Niveau d'un district : T1 à T3.
pub fn tier_option(description: &str) -> IntegerBuilder {
    IntegerBuilder::new("niveau", description)
        .choices((1..=districts::TIER_MAX).map(|tier| (districts::tier_label(tier), tier)))
}

pub async fn handle(ix: &Ix, options: &Options) -> Result<()> {
    let text = |name: &str| options.string(name);
    match options.sub() {
        "alerte" => alert(ix, text("base").as_deref()).await,
        "base" => {
            let district = text("district").unwrap_or_default();
            let form =
                SpotForm { district: &district, tier: options.integer("niveau"), colony: options.integer("colonie") };
            save_base(ix, text("equipe").as_deref(), &form).await
        }
        "bases" => list(ix).await,
        "district" => {
            let fix = DistrictFix {
                district: text("district").unwrap_or_default(),
                name: text("nom"),
                tier: options.integer("niveau"),
                remove: options.boolean("supprimer").unwrap_or(false),
            };
            correct_district(ix, &fix).await
        }
        "defense" => toggle_defense(ix).await,
        "clore" => {
            let outcome = text("issue").as_deref().and_then(Outcome::from_code).unwrap_or(Outcome::Repousse);
            close(ix, &text("alerte").unwrap_or_default(), outcome, text("attaquant").as_deref()).await
        }
        _ => Ok(()),
    }
}

/// Bases du cycle (`alerte`), équipes où l'on peut déclarer (`equipe`), districts connus (`district`),
/// alertes ouvertes (`clore`).
pub async fn autocomplete(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.autocomplete(Vec::new()).await;
    };
    if !permissions::can(ix, Perm::RaidAlerter).await? {
        return ix.autocomplete(Vec::new()).await;
    }
    let guild = guild_id.to_string();
    let db = &ix.ctx.db;
    let typed = options.focused.as_ref().map(|(_, value)| value.to_lowercase()).unwrap_or_default();
    let labelled: Vec<(String, String)> = match options.focused.as_ref().map(|(name, _)| name.as_str()) {
        // `/raid base` reçoit « Fall Rock T2 » (relu par `districts::parse`) ; `/raid district`, l'identifiant.
        Some("district") => district_choices(db, &guild, options.sub() == "district").await?,
        Some("base") => service::bases(db, &guild)
            .await?
            .into_iter()
            .map(|b| (format!("{} — {}", b.team_name, b.spot().label()), b.id))
            .collect(),
        Some("equipe") => {
            if permissions::can(ix, Perm::RaidGerer).await? {
                all_teams(ix, &guild).await?
            } else {
                service::titular_teams(db, &guild, &ix.user_id().to_string())
                    .await?
                    .into_iter()
                    .map(|(id, name)| (name, id))
                    .collect()
            }
        }
        _ => service::open(db, &guild).await?.iter().map(|a| (alert_label(a), a.id.clone())).collect(),
    };
    let choices = labelled
        .into_iter()
        .filter(|(label, _)| label.to_lowercase().contains(&typed))
        .take(25)
        .map(|(label, id)| choice(&truncate(&label, 100), id))
        .collect();
    ix.autocomplete(choices).await
}

/// Équipes des cycles en cours : nom, identifiant.
async fn all_teams(ix: &Ix, guild: &str) -> Result<Vec<(String, String)>> {
    let mut teams = Vec::new();
    for cycle in crate::modules::cycle::service::active(&ix.ctx.db, guild).await? {
        for team in crate::modules::equipes::service::board(&ix.ctx.db, guild, &cycle.id).await? {
            teams.push((team.name, team.id));
        }
    }
    Ok(teams)
}

/// Libellé d'une alerte hors Markdown (autocomplétion) : équipe et heure.
pub fn alert_label(alert: &Alert) -> String {
    format!("{} — {}", views::alert_title(alert), format_date_label(alert.raised_at))
}

/// Réponse éphémère, en tenant compte d'une réponse différée.
pub async fn say(ix: &Ix, text: impl Into<String>) -> Result<()> {
    let text = truncate(&text.into(), MESSAGE_LIMIT);
    if ix.answered() { ix.edit(Reply::text(text)).await } else { ix.reply(Reply::ephemeral(text)).await }
}

/// Serveur de l'interaction, ou réponse « en serveur uniquement ».
pub async fn guild_of(ix: &Ix) -> Result<Option<String>> {
    match ix.guild_id() {
        Some(guild_id) => Ok(Some(guild_id.to_string())),
        None => ix.reply(Reply::ephemeral(GUILD_ONLY)).await.map(|()| None),
    }
}

/// Droit d'alerter et appartenance au clan : rien au nom de quelqu'un d'extérieur.
pub async fn may_act(ix: &Ix) -> Result<bool> {
    Ok(permissions::require(ix, Perm::RaidAlerter).await?
        && permissions::require_member(ix, ix.user_id(), &ix.username()).await?)
}

/// Lance une alerte. Sans base précisée : celle de l'équipe de la personne
/// si elle n'en a qu'une, sinon le choix parmi les bases du cycle.
pub async fn alert(ix: &Ix, base_id: Option<&str>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_act(ix).await? {
        return Ok(());
    }
    let me = ix.user_id().to_string();
    let base_id = match base_id.map(str::trim).filter(|b| !b.is_empty()) {
        Some(id) => id.to_owned(),
        None => {
            let mine = service::my_bases(&ix.ctx.db, &guild, &me).await?;
            if let [only] = mine.as_slice() {
                only.id.clone()
            } else {
                let bases = service::bases(&ix.ctx.db, &guild).await?;
                if bases.is_empty() {
                    return say(
                        ix,
                        "Aucune base n'est déclarée sur le cycle en cours : un titulaire la déclare avec `/raid base`.",
                    )
                    .await;
                }
                return ix
                    .reply(Reply::ephemeral("Quelle base est attaquée ?").with_components(views::base_menu(&bases)))
                    .await;
            }
        }
    };
    ix.defer(true).await?;
    let manager = permissions::can(ix, Perm::RaidGerer).await?;
    let alert = match actions::raise(&ix.ctx, &guild, &base_id, &me, manager).await? {
        Ok(alert) => alert,
        Err(message) => return say(ix, message).await,
    };
    audit::record(ix, Entry::new(Action::RaidAlert, None, views::journal_raised(&alert))).await;
    let mut text = format!("🚨 Alerte lancée : **{}**.", views::alert_title(&alert));
    text.push_str(&match alert.warned_count {
        0 => " Personne de la Défense n'est en jeu : tout le rôle est appelé.".to_owned(),
        n => format!(" {n} défenseur(s) en jeu prévenu(s) ; sans réponse dans la minute, tout le rôle est appelé."),
    });
    if let Some(link) = publish::link(&ix.ctx, &alert).await? {
        text.push_str(&format!("\n{link}"));
    } else {
        text.push_str("\nAucun salon d'alerte n'est réglé : un admin le règle avec `/config raid salon:#…`.");
    }
    say(ix, text).await
}

/// Déclare ou corrige une base. Sans équipe précisée : celle où la personne est titulaire.
pub async fn save_base(ix: &Ix, team: Option<&str>, spot: &SpotForm<'_>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_act(ix).await? {
        return Ok(());
    }
    let me = ix.user_id().to_string();
    let manager = permissions::can(ix, Perm::RaidGerer).await?;
    let team_id = match team.map(str::trim).filter(|t| !t.is_empty()) {
        Some(id) => id.to_owned(),
        None => match service::titular_teams(&ix.ctx.db, &guild, &me).await?.as_slice() {
            [(id, _)] => id.clone(),
            [] => return say(ix, actions::NOT_TITULAR).await,
            _ => return say(ix, "Tu es titulaire de plusieurs équipes : précise laquelle (option `equipe`).").await,
        },
    };
    ix.defer(true).await?;
    let base = match actions::save_base(&ix.ctx, &guild, &team_id, spot, &me, manager).await? {
        Ok(base) => base,
        Err(message) => return say(ix, message).await,
    };
    audit::record(ix, Entry::new(Action::RaidBase, None, views::journal_base(&base.team_name, &base.spot()))).await;
    say(ix, format!("🏠 Base de **{}** : {}. L'alerte partira sans saisie.", base.team_name, base.spot().label())).await
}

/// `/raid district` : district visé (identifiant proposé, ou nom tapé) et ce qui change.
pub struct DistrictFix {
    pub district: String,
    pub name: Option<String>,
    pub tier: Option<i64>,
    pub remove: bool,
}

/// Corrige ou retire un district (`raid.districts`).
pub async fn correct_district(ix: &Ix, fix: &DistrictFix) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !(permissions::require(ix, Perm::RaidDistricts).await?
        && permissions::require_member(ix, ix.user_id(), &ix.username()).await?)
    {
        return Ok(());
    }
    let db = &ix.ctx.db;
    let typed = fix.district.trim();
    let known = match districts::service::get(db, &guild, typed).await? {
        Some(district) => Some(district),
        None => match districts::parse(typed, None) {
            Ok(input) => districts::service::find(db, &guild, &input.name).await?,
            Err(_) => None,
        },
    };
    let Some(district) = known else { return say(ix, actions::NO_DISTRICT).await };
    let before = district.label();
    if fix.remove {
        ix.defer(true).await?;
        return match actions::remove_district(&ix.ctx, &guild, &district.id).await? {
            Ok(removed) => {
                audit::record(ix, Entry::new(Action::RaidDistrictRemove, None, format!("**{}**", removed.label())))
                    .await;
                say(ix, format!("🗺️ District retiré : **{}**.", removed.label())).await
            }
            Err(message) => say(ix, message).await,
        };
    }
    if fix.name.is_none() && fix.tier.is_none() {
        return say(
            ix,
            format!(
                "🗺️ **{before}**. Pour le corriger : `/raid district district:{} nom:… niveau:…` ; pour le retirer, \
                 ajoute l'option `supprimer`.",
                district.name
            ),
        )
        .await;
    }
    ix.defer(true).await?;
    let me = ix.user_id().to_string();
    match actions::correct_district(&ix.ctx, &guild, &district.id, (fix.name.as_deref(), fix.tier), &me).await? {
        Ok(districts::service::Corrected::Unchanged(district)) => say(ix, views::district_unchanged(&district)).await,
        Ok(corrected) => {
            let journal = views::journal_district(&corrected, &before);
            audit::record(ix, Entry::new(Action::RaidDistrict, None, journal.clone())).await;
            say(ix, format!("🗺️ District corrigé : {journal}.")).await
        }
        Err(message) => say(ix, message).await,
    }
}

/// Bases du cycle et alertes en cours.
pub async fn list(ix: &Ix) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::RaidAlerter).await? {
        return Ok(());
    }
    let bases = service::bases(&ix.ctx.db, &guild).await?;
    let open = service::open(&ix.ctx.db, &guild).await?;
    let mut lines = vec!["🏠 **Bases du cycle**".to_owned()];
    if bases.is_empty() {
        lines.push("Aucune base déclarée : un titulaire la déclare avec `/raid base`.".to_owned());
    }
    lines.extend(bases.iter().map(|b| format!("• **{}** — {}", b.team_name, b.spot().label())));
    if !open.is_empty() {
        lines.push(String::new());
        lines.push("🚨 **Alertes en cours**".to_owned());
        for alert in &open {
            let title = match publish::link(&ix.ctx, alert).await? {
                Some(link) => format!("[{}]({link})", views::alert_title(alert)),
                None => views::alert_title(alert),
            };
            lines.push(format!("• {title} — <t:{}:R>", alert.raised_at.unix()));
        }
    }
    let past = service::history(&ix.ctx.db, &guild, HISTORY_SHOWN).await?;
    if !past.is_empty() {
        lines.push(String::new());
        lines.push("🏁 **Dernières alertes**".to_owned());
        lines.extend(past.iter().map(|alert| format!("• {}", views::history_line(alert))));
    }
    say(ix, lines.join("\n")).await
}

/// Active ou coupe le rôle Défense de la personne.
pub async fn toggle_defense(ix: &Ix) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    // Couper son rôle reste permis hors du clan : un ancien membre ne doit plus recevoir les alertes.
    let role = super::config::get(&ix.ctx.db, &guild).await?.defense_role_id;
    let removing = actions::has_defense(&ix.ctx, &guild, &ix.user_id().to_string(), role.as_deref()) == Some(true);
    if !removing && !may_act(ix).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    match actions::set_defense(&ix.ctx, &guild, &ix.user_id().to_string(), None).await? {
        Ok(true) => say(ix, "🛡️ Rôle Défense activé : tu seras prévenu des raids sur les bases du clan.").await,
        Ok(false) => say(ix, "🛡️ Rôle Défense coupé : tu ne seras plus appelé pour les raids.").await,
        Err(message) => say(ix, message).await,
    }
}

/// « J'arrive » sur une alerte.
pub async fn respond(ix: &Ix, alert_id: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_act(ix).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    match actions::respond(&ix.ctx, &guild, alert_id, &ix.user_id().to_string()).await? {
        Ok(alert) => {
            let mut text = format!("🛡️ Noté : tu arrives sur **{}**.", views::alert_title(&alert));
            if let Some(voice) = &alert.voice_channel_id {
                text.push_str(&format!(" Vocal de défense : <#{voice}>."));
            }
            say(ix, text).await
        }
        Err(message) => say(ix, message).await,
    }
}

/// Clôt une alerte avec son issue.
pub async fn close(ix: &Ix, alert_id: &str, outcome: Outcome, attacker: Option<&str>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !may_act(ix).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    let manager = permissions::can(ix, Perm::RaidGerer).await?;
    let me = ix.user_id().to_string();
    let alert = match actions::close(&ix.ctx, &guild, alert_id.trim(), (outcome, attacker), &me, manager).await? {
        Ok(alert) => alert,
        Err(message) => return say(ix, message).await,
    };
    audit::record(ix, Entry::new(Action::RaidClose, None, views::journal_closed(&alert))).await;
    say(ix, format!("{} Alerte close : **{}**.", outcome.emoji(), views::alert_title(&alert))).await
}

/// `/config raid`.
pub fn config_subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new("raid", "Alerte raid : salon, rôle Défense, vocaux, délais anti-abus")
        .option(
            ChannelBuilder::new("salon", "Salon du panneau, où chaque alerte est publiée")
                .channel_types([ChannelType::GuildText]),
        )
        .option(RoleBuilder::new("role_defense", "Rôle « Défense » : qui est prévenu des raids"))
        .option(
            ChannelBuilder::new("categorie_vocaux", "Catégorie des vocaux de défense (ouverts à l'alerte)")
                .channel_types([ChannelType::GuildCategory]),
        )
        .option(BooleanBuilder::new("sans_vocaux", "Oui : retire la catégorie, plus de vocal de défense"))
        .option(
            IntegerBuilder::new("delai_base", "Minutes sans nouvelle alerte sur une base après sa clôture (défaut 5)")
                .min_value(0)
                .max_value(COOLDOWN_MAX_MINUTES),
        )
        .option(
            IntegerBuilder::new("alertes_par_heure", "Alertes qu'une personne peut lancer en une heure (défaut 3)")
                .min_value(1)
                .max_value(HOURLY_LIMIT_MAX),
        )
}

pub async fn config(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    let changes = config::Changes {
        channel_id: options.channel("salon").map(|id| id.to_string()),
        defense_role_id: options.role("role_defense").map(|id| id.to_string()),
        voice_category_id: options.channel("categorie_vocaux").map(|id| id.to_string()),
        clear_voice: options.boolean("sans_vocaux").unwrap_or(false),
        base_cooldown_minutes: options.integer("delai_base"),
        hourly_limit: options.integer("alertes_par_heure"),
    };
    let settings = if changes.is_empty() {
        config::get(&ix.ctx.db, &guild).await?
    } else {
        if !ix.has_permission(Permissions::MANAGE_GUILD) {
            return ix.reply(Reply::ephemeral(MANAGE_GUILD_ONLY)).await;
        }
        if let Err(message) = changes.check(&guild) {
            return ix.reply(Reply::ephemeral(message)).await;
        }
        if let (Some(role), Some(guild_id)) = (changes.defense_role_id.as_deref(), ix.guild_id())
            && let Some(refusal) = config::role_refusal(&ix.ctx, guild_id, role).await?
        {
            return ix.reply(Reply::ephemeral(refusal)).await;
        }
        let settings = config::update(&ix.ctx.db, &guild, &changes, DbTime::now()).await?;
        if changes.channel_id.is_some() {
            publish::refresh_panel(&ix.ctx, &guild).await;
        }
        settings
    };
    let shown =
        |id: Option<&str>, prefix: &str, missing: &str| id.map_or(missing.to_owned(), |id| format!("<{prefix}{id}>"));
    let lines = [
        format!("Salon d'alerte : {}", shown(settings.channel_id.as_deref(), "#", "aucun (`/config raid salon:#…`)")),
        format!(
            "Rôle Défense : {}",
            shown(
                settings.defense_role_id.as_deref(),
                "@&",
                "aucun (`/config raid role_defense:@…`) : l'appel vise le rôle membre"
            )
        ),
        format!(
            "Vocaux de défense : {}",
            shown(settings.voice_category_id.as_deref(), "#", "pas de vocal (`/config raid categorie_vocaux:…`)")
        ),
        format!(
            "Anti-abus : {} min par base après une clôture, {} alertes par heure et par personne",
            settings.base_cooldown_minutes, settings.hourly_limit
        ),
    ];
    ix.reply(Reply::ephemeral(lines.join("\n"))).await
}
