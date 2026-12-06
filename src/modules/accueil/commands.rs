//! `/config accueil` : salon et contenu du message de bienvenue, salons cités,
//! messages de départ. Sans option, affiche les réglages.

use super::{Clear, Patch, Settings, service};
use crate::{
    discord::{
        interaction::{GUILD_ONLY, Ix, Reply},
        options::Options,
        rights::{self, Problem},
    },
    modules::{
        audit::{self, Action, Entry},
        permissions::{self, Perm},
    },
    util::{
        format::{MESSAGE_LIMIT, truncate},
        time::DbTime,
    },
};
use anyhow::Result;
use twilight_model::channel::ChannelType;
use twilight_util::builder::command::{BooleanBuilder, ChannelBuilder, StringBuilder, SubCommandBuilder};

/// Choix de `retirer:` : libellé, valeur d'une lettre. Tout est court : `/config`
/// entier doit tenir sous 4000 octets, avec de la marge (`config_keeps_room_under_the_discord_limit`).
const CLEARS: [(&str, &str, Clear); 7] = [
    ("bienvenue", "b", Clear::Welcome),
    ("texte", "t", Clear::Text),
    ("image", "i", Clear::Image),
    ("règlement", "r", Clear::Rules),
    ("candidatures", "c", Clear::Apply),
    ("discussion", "g", Clear::General),
    ("départs", "d", Clear::Leave),
];

fn text_channel(name: &str, description: &str) -> ChannelBuilder {
    ChannelBuilder::new(name, description).channel_types([ChannelType::GuildText, ChannelType::GuildAnnouncement])
}

/// `/config accueil`. Descriptions brèves pour la même raison.
pub fn config_subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new("accueil", "Arrivées et départs")
        .option(text_channel("salon", "Bienvenue"))
        .option(StringBuilder::new("texte", "Texte d'accueil").max_length(super::TEXT_MAX as u16))
        .option(StringBuilder::new("image", "Image (https)").max_length(super::URL_MAX as u16))
        .option(text_channel("reglement", "Règlement"))
        .option(text_channel("candidatures", "Candidatures"))
        .option(text_channel("general", "Discussion"))
        .option(text_channel("salon_depart", "Départs"))
        .option(BooleanBuilder::new("depart", "Départs actifs"))
        .option(
            StringBuilder::new("retirer", "Effacer")
                .choices(CLEARS.iter().map(|(label, value, _)| (*label, *value)).collect::<Vec<_>>()),
        )
}

/// Changement demandé par les options saisies.
fn patch(options: &Options) -> Patch {
    let channel = |name: &str| options.channel(name).map(|id| id.to_string());
    Patch {
        channel: channel("salon"),
        text: options.string("texte"),
        image: options.string("image"),
        rules: channel("reglement"),
        apply: channel("candidatures"),
        general: channel("general"),
        leave_channel: channel("salon_depart"),
        leave_enabled: options.boolean("depart"),
        clear: options
            .string("retirer")
            .and_then(|value| CLEARS.iter().find(|(_, code, _)| *code == value).map(|(.., clear)| *clear)),
    }
}

/// Réglages lisibles, pour la réponse.
fn describe(settings: &Settings) -> String {
    let channel = |id: &Option<String>| id.as_ref().map_or_else(|| "aucun".to_owned(), |id| format!("<#{id}>"));
    let welcome = match &settings.channel_id {
        Some(id) => format!("<#{id}>"),
        None => "aucun (`/config accueil salon:#…`) : pas de message de bienvenue".to_owned(),
    };
    let leave = match (settings.leave_enabled, super::goodbye_channel(settings)) {
        (false, _) => "désactivés (`/config accueil depart:true`)".to_owned(),
        (true, Some(id)) => format!("actifs, dans <#{id}>"),
        (true, None) => "actifs, mais aucun salon réglé".to_owned(),
    };
    let text = settings.text.as_deref().map_or_else(|| "texte par défaut".to_owned(), |t| truncate(t, 300));
    format!(
        "👋 **Accueil**\n**Salon d'accueil** : {welcome}\n**Texte** : {text}\n**Image** : {}\n**Règlement** : {} · \
         **Candidatures** : {} · **Discussion** : {}\n**Départs** : {leave}",
        settings.image_url.as_deref().unwrap_or("aucune"),
        channel(&settings.rules_channel_id),
        channel(&settings.apply_channel_id),
        channel(&settings.general_channel_id),
    )
}

pub async fn config(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    if !permissions::require(ix, Perm::AccueilRegler).await? {
        return Ok(());
    }
    let guild = guild_id.to_string();
    let current = service::get(&ix.ctx.db, &guild).await?;
    let patch = patch(options);
    let post = |what: &str, id: &str, needed| rights::check(&ix.ctx, what, id, needed, false);
    if patch.is_empty() {
        let text = with_problems(describe(&current), &super::post_problems(&current, &post));
        return ix.reply(Reply::ephemeral(truncate(&text, MESSAGE_LIMIT))).await;
    }
    let next = match patch.apply(&current) {
        Ok(next) => next,
        Err(message) => return ix.reply(Reply::ephemeral(message)).await,
    };
    let saved = service::save(&ix.ctx.db, &guild, &next, DbTime::now()).await?;
    audit::record(ix, Entry::new(Action::Config, None, super::summary(&saved))).await;
    let problems = super::post_problems(&saved, &post);
    let head =
        if problems.is_empty() { "✅ Réglages enregistrés." } else { "⚠️ Réglages enregistrés, mais :" };
    let text = format!("{head}\n{}", with_problems(describe(&saved), &problems));
    ix.reply(Reply::ephemeral(truncate(&text, MESSAGE_LIMIT))).await
}

/// Réglages suivis de ce qui empêchera le bot de publier : en tête, pour ne pas être coupés.
fn with_problems(described: String, problems: &[Problem]) -> String {
    let mut lines: Vec<String> = problems.iter().map(|problem| format!("⚠️ {}", problem.for_discord())).collect();
    lines.push(described);
    lines.join("\n")
}
