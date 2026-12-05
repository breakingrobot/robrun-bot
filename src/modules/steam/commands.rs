//! `/steam` (lier, délier, profil, visibilité, alerte) et `/config steam`.

use super::{ProfileRef, State, api, link_panel, panel, parse_profile, profile_url, service, store};
use crate::{
    context::Ctx,
    discord::{
        embed::EmbedBuilder,
        interaction::{GUILD_ONLY, Ix, MANAGE_GUILD_ONLY, Reply},
        options::Options,
        site,
    },
    modules::{
        audit::{self, Action, Entry},
        permissions::{self, Perm},
    },
    util::{
        format::field,
        time::{DbTime, days},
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
    id::{
        Id,
        marker::{GuildMarker, UserMarker},
    },
};
use twilight_util::builder::command::{
    BooleanBuilder, ChannelBuilder, CommandBuilder, StringBuilder, SubCommandBuilder, UserBuilder,
};

const COLOR: u32 = 0x1b2838;

pub fn definition() -> Command {
    let member = |description: &str| UserBuilder::new("membre", description);
    CommandBuilder::new("steam", "Liaison Steam, profil et temps de jeu", CommandType::ChatInput)
        .contexts([InteractionContextType::Guild])
        .option(
            SubCommandBuilder::new("lier", "Lier ton compte Steam (staff : celui d'un membre, par son profil)")
                .option(StringBuilder::new("profil", "Staff : adresse du profil Steam, SteamID64 ou code ami"))
                .option(member("Staff : membre dont tu lies le compte")),
        )
        .option(
            SubCommandBuilder::new("delier", "Délier ton compte Steam (staff : celui d'un membre)")
                .option(member("Staff : membre à délier")),
        )
        .option(
            SubCommandBuilder::new("profil", "Compte Steam et temps de jeu (7 jours, cycle, total Steam)")
                .option(member("Membre à afficher (toi par défaut)")),
        )
        .option(SubCommandBuilder::new("visible", "Montrer ou masquer ton compte Steam aux autres membres").option(
            BooleanBuilder::new("actif", "Oui : visible des membres ; non : visible du staff seul").required(true),
        ))
        .option(
            SubCommandBuilder::new("alerte", "Être prévenu en privé quand un coéquipier lance le jeu")
                .option(BooleanBuilder::new("actif", "Oui : recevoir les alertes ; non : les arrêter").required(true)),
        )
        .build()
}

pub async fn handle(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    match options.sub() {
        "lier" => link(ix, options, guild_id).await,
        "delier" => unlink(ix, options, guild_id).await,
        "profil" => {
            if !permissions::require(ix, Perm::SteamVoir).await? {
                return Ok(());
            }
            let target = options.user("membre").unwrap_or_else(|| ix.user_id());
            let name = options.user_name(target);
            show_profile(ix, guild_id, target, &name).await
        }
        "visible" => set_visible(ix, guild_id, options.boolean("actif").unwrap_or(true)).await,
        "alerte" => set_alert(ix, guild_id, options.boolean("actif").unwrap_or(true)).await,
        _ => Ok(()),
    }
}

/// Réponse « lie ton compte » : bouton vers la connexion Steam du site.
pub async fn reply_link(ix: &Ix, guild_id: Id<GuildMarker>) -> Result<()> {
    let Some(url) = super::link_url(&ix.ctx, guild_id) else {
        return ix
            .reply(Reply::ephemeral(
                "La connexion Steam du site n'est pas configurée : demande à un lead de lier ton compte avec \
                 `/steam lier profil:… membre:@…`.",
            ))
            .await;
    };
    let reply = Reply::ephemeral(
        "Connecte-toi avec Steam sur le site du clan : ton compte sera lié et prouvé. Le bot ne voit jamais ton \
         mot de passe.",
    )
    .with_components(vec![crate::discord::components::row(vec![site::link_button(url, "Lier mon compte Steam")])]);
    ix.reply(reply).await
}

/// SteamID64 désigné par une saisie, ou le message d'erreur à montrer.
async fn resolve(ctx: &Ctx, raw: &str) -> Result<Result<String, String>> {
    match parse_profile(raw) {
        None => Ok(Err("Profil Steam illisible : colle l'adresse du profil (steamcommunity.com/…), le SteamID64 ou \
                        le code ami."
            .to_owned())),
        Some(ProfileRef::Id(id)) => Ok(Ok(id)),
        Some(ProfileRef::Vanity(name)) => {
            let Some(key) = ctx.config.steam_api_key.as_deref() else {
                return Ok(Err("Sans clé d'API Steam, un nom personnalisé ne peut pas être lu : donne l'adresse \
                               /profiles/… ou le SteamID64."
                    .to_owned()));
            };
            Ok(api::resolve_vanity(key, &name)
                .await?
                .ok_or_else(|| format!("Aucun compte Steam ne porte le nom personnalisé « {name} ».")))
        }
    }
}

async fn link(ix: &Ix, options: &Options, guild_id: Id<GuildMarker>) -> Result<()> {
    let target = options.user("membre");
    let Some(raw) = options.string("profil") else {
        if target.is_some_and(|target| target != ix.user_id()) {
            return ix
                .reply(Reply::ephemeral(
                    "Pour lier le compte d'un autre membre, indique son profil : `/steam lier profil:… membre:@…`.",
                ))
                .await;
        }
        return reply_link(ix, guild_id).await;
    };
    // Secours : saisie d'un profil, réservée au staff (le compte n'est pas prouvé).
    if !permissions::require(ix, Perm::SteamLierAutrui).await? {
        return Ok(());
    }
    let target = target.unwrap_or_else(|| ix.user_id());
    let name = options.user_name(target);
    if !permissions::require_member(ix, target, &name).await? {
        return Ok(());
    }
    ix.defer(true).await?;
    let steam_id = match resolve(&ix.ctx, &raw).await? {
        Ok(steam_id) => steam_id,
        Err(message) => return ix.edit(Reply::ephemeral(message)).await,
    };
    let guild = guild_id.to_string();
    let user = target.to_string();
    let by = ix.user_id().to_string();
    let new = service::NewLink { guild: &guild, user: &user, steam_id: &steam_id, verified: false, by: &by };
    match service::link(&ix.ctx.db, new).await? {
        service::LinkOutcome::TakenBy(holder) => {
            ix.edit(Reply::ephemeral(format!(
                "Ce compte Steam est déjà lié à <@{holder}>. Délie-le d'abord avec `/steam delier membre:@…`."
            )))
            .await
        }
        service::LinkOutcome::Linked => {
            let url = profile_url(&steam_id);
            audit::record(ix, Entry::new(Action::SteamLinkFor, Some(user.clone()), format!("Compte Steam : {url}")))
                .await;
            super::changed(&ix.ctx, &guild).await;
            ix.edit(Reply::ephemeral(format!(
                "Compte Steam {url} lié à <@{user}> (saisi par le staff, non prouvé). Son état apparaîtra à la \
                 prochaine relève."
            )))
            .await
        }
    }
}

async fn unlink(ix: &Ix, options: &Options, guild_id: Id<GuildMarker>) -> Result<()> {
    let target = options.user("membre").unwrap_or_else(|| ix.user_id());
    let other = target != ix.user_id();
    if other && !permissions::require(ix, Perm::SteamLierAutrui).await? {
        return Ok(());
    }
    let guild = guild_id.to_string();
    let user = target.to_string();
    let removed = service::unlink(&ix.ctx.db, &guild, &user).await?;
    store::forget(&ix.ctx.db, &guild, &user).await?;
    if !removed {
        let message = if other {
            format!("<@{user}> n'a pas de compte Steam lié.")
        } else {
            "Tu n'as pas de compte Steam lié.".to_owned()
        };
        return ix.reply(Reply::ephemeral(message)).await;
    }
    if other {
        audit::record(ix, Entry::new(Action::SteamUnlinkFor, Some(user.clone()), String::new())).await;
    }
    super::changed(&ix.ctx, &guild).await;
    let message = if other {
        format!("Compte Steam de <@{user}> délié : sa présence et son temps de jeu sont effacés.")
    } else {
        "Ton compte Steam est délié : ta présence et ton temps de jeu sont effacés.".to_owned()
    };
    ix.reply(Reply::ephemeral(message)).await
}

/// Durée lisible : « 45 min », « 3 h 05 ».
pub fn duration_label(seconds: i64) -> String {
    let minutes = seconds.max(0) / 60;
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, minutes) => format!("{hours} h {minutes:02}"),
    }
}

fn state_label(state: &State) -> String {
    match state {
        State::InGame => "🎮 En jeu".to_owned(),
        State::Other(game) if !game.is_empty() => format!("🟢 En ligne, sur {game}"),
        State::Other(_) | State::Online => "🟢 En ligne".to_owned(),
        State::Offline => "⚫ Hors ligne".to_owned(),
        State::Private => "🔒 Profil privé : le temps de jeu n'est plus compté".to_owned(),
    }
}

/// Profil Steam d'un membre : compte, état, temps de jeu suivi par le bot.
pub async fn show_profile(ix: &Ix, guild_id: Id<GuildMarker>, target: Id<UserMarker>, name: &str) -> Result<()> {
    let db = &ix.ctx.db;
    let guild = guild_id.to_string();
    let user = target.to_string();
    let own = target == ix.user_id();
    let Some(presence) = service::roster(db, &guild).await?.into_iter().find(|p| p.link.user_id == user) else {
        if own {
            return reply_link(ix, guild_id).await;
        }
        return ix.reply(Reply::ephemeral(format!("<@{user}> n'a pas lié son compte Steam."))).await;
    };
    // Lien masqué : visible du membre lui-même et du staff seulement.
    // Même droit que la fiche membre du site.
    if presence.link.hidden && !own && !permissions::can(ix, Perm::MembreFiche).await? {
        return ix.reply(Reply::ephemeral(format!("<@{user}> a masqué son compte Steam aux autres membres."))).await;
    }
    let link = &presence.link;
    let now = DbTime::now();
    let week = service::playtime(db, &guild, &user, DbTime(now.0 - days(7)), now).await?;
    let account = format!(
        "[{}]({}){}{}",
        link.persona_name.as_deref().unwrap_or("Profil Steam"),
        profile_url(&link.steam_id),
        if link.verified { " · ✅ prouvé" } else { " · saisi par le staff" },
        if link.hidden { " · 🙈 masqué aux membres" } else { "" },
    );
    let mut fields = vec![
        field("Compte", account, false),
        field("État", state_label(&presence.state), false),
        field("Temps de jeu, 7 derniers jours", duration_label(week), true),
    ];
    for cycle in crate::modules::cycle::service::active(db, &guild).await? {
        let seconds = service::playtime(db, &guild, &user, cycle.opened_at, cycle.wipe_at.min(now)).await?;
        fields.push(field(format!("Cycle {}", cycle.server_id), duration_label(seconds), true));
    }
    // Relevé Steam quotidien, à côté du temps mesuré par le bot.
    let reading = super::playtime::reading(db, &guild, &user).await?;
    for (name, value) in super::playtime::fields(reading.as_ref(), &profile_url(&link.steam_id), own) {
        let inline = !value.contains('\n');
        fields.push(field(name, value, inline));
    }
    let mut embed = EmbedBuilder::new().title(format!("Steam — {name}")).color(COLOR);
    for field in fields {
        embed = embed.field(field);
    }
    let embed = embed.build();
    let reply =
        Reply::embed(embed).hidden().with_components(site::row_for(&ix.ctx, guild_id, site::Page::Membre(target)));
    ix.reply(reply).await
}

pub async fn set_visible(ix: &Ix, guild_id: Id<GuildMarker>, visible: bool) -> Result<()> {
    let name = ix.username();
    if !permissions::require_member(ix, ix.user_id(), &name).await? {
        return Ok(());
    }
    let guild = guild_id.to_string();
    if !service::set_hidden(&ix.ctx.db, &guild, &ix.user_id().to_string(), !visible).await? {
        return reply_link(ix, guild_id).await;
    }
    super::changed(&ix.ctx, &guild).await;
    ix.reply(Reply::ephemeral(if visible {
        "Ton compte Steam est visible des membres du clan."
    } else {
        "Ton compte Steam est masqué aux autres membres (le staff le voit toujours) et n'apparaît plus dans « Qui est en jeu »."
    }))
    .await
}

pub async fn set_alert(ix: &Ix, guild_id: Id<GuildMarker>, on: bool) -> Result<()> {
    let name = ix.username();
    if !permissions::require_member(ix, ix.user_id(), &name).await? {
        return Ok(());
    }
    store::set_watch(&ix.ctx.db, &guild_id.to_string(), &ix.user_id().to_string(), on).await?;
    ix.reply(Reply::ephemeral(if on {
        "C'est noté : tu seras prévenu quand un coéquipier lance ROB RUN, comme réglé dans `/notifications` (compte Steam lié requis pour lui)."
    } else {
        "Tu ne recevras plus d'alerte quand ton équipe se connecte."
    }))
    .await
}

/// `/config steam`.
pub fn config_subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new("steam", "Steam : salons des panneaux et accueil des nouveaux (sans option : affiche)")
        .option(
            ChannelBuilder::new("salon_presence", "Salon du panneau « Qui est en jeu »")
                .channel_types([ChannelType::GuildText]),
        )
        .option(
            ChannelBuilder::new("salon_liaison", "Salon du panneau « Lier ton compte Steam »")
                .channel_types([ChannelType::GuildText]),
        )
        .option(BooleanBuilder::new(
            "accueil",
            "Message privé d'accueil et relances aux nouveaux membres sans compte lié",
        ))
}

fn describe(config: &store::Config) -> String {
    let channel = |id: &Option<String>| id.as_deref().map_or("aucun".to_owned(), |id| format!("<#{id}>"));
    format!(
        "**Qui est en jeu** : {}\n**Lier ton compte Steam** : {}\n**Accueil en message privé** : {}",
        channel(&config.presence_channel_id),
        channel(&config.link_channel_id),
        if config.welcome { "activé" } else { "désactivé" },
    )
}

pub async fn config(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    let guild = guild_id.to_string();
    let presence = options.channel("salon_presence").map(|id| id.to_string());
    let link = options.channel("salon_liaison").map(|id| id.to_string());
    let welcome = options.boolean("accueil");
    let mut config = store::config(&ix.ctx.db, &guild).await?;
    if presence.is_none() && link.is_none() && welcome.is_none() {
        return ix.reply(Reply::ephemeral(format!("Réglages Steam :\n{}", describe(&config)))).await;
    }
    if !ix.has_permission(Permissions::MANAGE_GUILD) {
        return ix.reply(Reply::ephemeral(MANAGE_GUILD_ONLY)).await;
    }
    ix.defer(true).await?;
    if presence.is_some() && presence != config.presence_channel_id {
        config.presence_channel_id = presence;
        config.presence_message_id = None;
    }
    if link.is_some() && link != config.link_channel_id {
        config.link_channel_id = link;
        config.link_message_id = None;
    }
    if let Some(welcome) = welcome {
        config.welcome = welcome;
    }
    store::save_config(&ix.ctx.db, &guild, &config).await?;
    // Un salon refusé (droits du bot) ne doit pas annuler le réglage : on le dit.
    let mut problems = Vec::new();
    if let Err(error) = link_panel::publish(&ix.ctx, &guild).await {
        tracing::warn!(?error, %guild, "panneau de liaison Steam impossible à publier");
        problems.push("le panneau « Lier ton compte Steam » n'a pas pu être publié (droits du bot dans le salon ?)");
    }
    if let Err(error) = panel::refresh(&ix.ctx, &guild, true).await {
        tracing::warn!(?error, %guild, "panneau « Qui est en jeu » impossible à publier");
        problems.push("le panneau « Qui est en jeu » n'a pas pu être publié (droits du bot dans le salon ?)");
    }
    let config = store::config(&ix.ctx.db, &guild).await?;
    let mut message = format!("Réglages Steam enregistrés :\n{}", describe(&config));
    for problem in problems {
        message.push_str(&format!("\n⚠️ Attention : {problem}"));
    }
    if ix.ctx.config.steam_api_key.is_none() {
        message
            .push_str("\n⚠️ La clé `STEAM_API_KEY` n'est pas réglée : le panneau ne suit pas encore qui est en jeu.");
    }
    ix.edit(Reply::ephemeral(message)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_read_naturally() {
        assert_eq!(duration_label(0), "0 min");
        assert_eq!(duration_label(45 * 60 + 30), "45 min");
        assert_eq!(duration_label(3 * 3600 + 5 * 60), "3 h 05");
    }
}
