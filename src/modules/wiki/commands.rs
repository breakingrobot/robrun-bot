//! Commandes du wiki : `/encyclopedie wiki cible:` (fiche d'une cible, avec
//! autocomplétion) et `/config wiki` (panneau « Matériel par braquage »).
//! Lecture sous `encyclopedie.consulter` (membres du clan), réglage sous
//! « Gérer le serveur », journalisé.

use super::{
    Target,
    config::{self, ChannelCheck, Plan},
    panel::{self, Published},
    parse, plain, service, views,
};
use crate::{
    discord::{
        interaction::{GUILD_ONLY, Ix, MANAGE_GUILD_ONLY, Reply, choice},
        options::Options,
        rights,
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
use twilight_model::{
    channel::ChannelType,
    guild::Permissions,
    id::{Id, marker::GuildMarker},
};
use twilight_util::builder::command::{BooleanBuilder, ChannelBuilder, StringBuilder, SubCommandBuilder};

const NOT_FOUND: &str = "Cible introuvable : choisis-la dans la liste proposée (`/encyclopedie wiki`).";
const NOT_READ: &str = "Les données de ROB RUN Wiki ne sont pas encore lues : réessaie dans quelques minutes.";

/// `/encyclopedie wiki`.
pub fn subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new("wiki", "Matériel d'un braquage selon ROB RUN Wiki : perceuses, clés, clé USB").option(
        StringBuilder::new("cible", "Braquage ou bâtiment (selon ROB RUN Wiki)").required(true).autocomplete(true),
    )
}

/// `/config wiki` : description courte, `/config` approche la limite de Discord.
pub fn config_subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new("wiki", "Panneau ROB RUN Wiki")
        .option(ChannelBuilder::new("salon", "Salon du panneau").channel_types([ChannelType::GuildText]))
        .option(BooleanBuilder::new("arreter", "Oui : retire le panneau"))
}

/// Cible cherchée par `/encyclopedie wiki cible:`.
#[derive(Debug)]
enum Found<'a> {
    One(&'a Target),
    /// Le nom tapé désigne plusieurs cibles (homonymes).
    Several(Vec<&'a Target>),
    Missing,
}

/// Cible choisie dans l'autocomplétion (chemin) ou tapée : libellé
/// d'autocomplétion (quartier compris), nom affiché (qualifié pour un
/// homonyme), nom seul ou nom de la page, sans les échappements Markdown gardés en base et
/// sans tenir compte des majuscules. Un nom tapé partagé par plusieurs cibles
/// ne choisit pas la première : elles sont toutes rendues.
fn find<'a>(targets: &'a [Target], typed: &str) -> Found<'a> {
    let typed = typed.trim();
    if let Some(target) = targets.iter().find(|t| t.slug == typed) {
        return Found::One(target);
    }
    let typed = typed.to_lowercase();
    let same = |text: &str| text.to_lowercase() == typed;
    let mut found: Vec<&Target> = targets.iter().filter(|t| same(&choice_label(t))).collect();
    if found.is_empty() {
        found = targets.iter().filter(|t| same(&t.plain_label()) || same(&plain(&t.name))).collect();
    }
    if found.is_empty() {
        // Le nom seul de la page (`city_mini_market_east`), montré par la fiche.
        found = targets.iter().filter(|t| t.slug.rsplit('/').next().is_some_and(same)).collect();
    }
    match found.as_slice() {
        [] => Found::Missing,
        [one] => Found::One(one),
        _ => Found::Several(found),
    }
}

/// Réponse à un nom tapé ambigu : les libellés de l'autocomplétion, quartier
/// compris, neutralisés pour le message.
fn ambiguous(targets: &[&Target]) -> String {
    let lines: Vec<String> = targets.iter().map(|t| format!("- {}", parse::neutralize(&choice_label(t)))).collect();
    format!("Plusieurs cibles portent ce nom :\n{}\nChoisis-la dans la liste proposée.", lines.join("\n"))
}

/// Fiche complète d'une cible, en éphémère, avec le lien vers sa page.
pub async fn reply_detail(ix: &Ix, target: &Target) -> Result<()> {
    ix.reply(Reply::components_v2(views::detail(target)).hidden()).await
}

/// `/encyclopedie wiki cible:` (droit déjà vérifié par `/encyclopedie`).
pub async fn show(ix: &Ix, options: &Options) -> Result<()> {
    let targets = service::targets(&ix.ctx.db).await?;
    if targets.is_empty() {
        return ix.reply(Reply::ephemeral(NOT_READ)).await;
    }
    match find(&targets, &options.string("cible").unwrap_or_default()) {
        Found::One(target) => reply_detail(ix, target).await,
        Found::Several(several) => ix.reply(Reply::ephemeral(truncate(&ambiguous(&several), MESSAGE_LIMIT))).await,
        Found::Missing => ix.reply(Reply::ephemeral(NOT_FOUND)).await,
    }
}

/// Libellé d'autocomplétion : « Looty Bay Bank — Downtown », « Convenience
/// Store (Est) — Downtown ». Discord l'affiche tel quel : sans les
/// échappements Markdown.
fn choice_label(target: &Target) -> String {
    let mut label = target.plain_label();
    if let Some(district) = &target.district {
        label.push_str(&format!(" — {}", plain(district)));
    }
    truncate(&label, 100)
}

/// Autocomplétion de `cible` (droit revérifié : la liste ne fuit pas hors du clan).
pub async fn autocomplete(ix: &Ix, options: &Options) -> Result<()> {
    if !permissions::can(ix, Perm::EncyclopedieConsulter).await? {
        return ix.autocomplete(Vec::new()).await;
    }
    let typed = options.focused.clone().unwrap_or_default().1.to_lowercase();
    let choices = service::targets(&ix.ctx.db)
        .await?
        .iter()
        .filter(|t| t.plain_label().to_lowercase().contains(&typed))
        .take(25)
        .map(|t| choice(&choice_label(t), t.slug.clone()))
        .collect();
    ix.autocomplete(choices).await
}

async fn say(ix: &Ix, text: impl Into<String>) -> Result<()> {
    let text = truncate(&text.into(), MESSAGE_LIMIT);
    if ix.answered() { ix.edit(Reply::text(text)).await } else { ix.reply(Reply::ephemeral(text)).await }
}

/// `/config wiki`. Journalise lui-même ce qu'il écrit : un affichage ou un
/// refus ne va pas au journal du staff.
pub async fn config(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    let (db, guild) = (&ix.ctx.db, guild_id.to_string());
    let salon = options.channel("salon");
    let stop = options.boolean("arreter").unwrap_or(false);
    if salon.is_none() && !stop {
        let settings = config::get(db, &guild).await?;
        return say(ix, config_text(&ix.ctx, guild_id, &settings)).await;
    }
    if !ix.has_permission(Permissions::MANAGE_GUILD) {
        return ix.reply(Reply::ephemeral(MANAGE_GUILD_ONLY)).await;
    }
    ix.defer(true).await?;
    let _guard = panel::lock(&guild).await;
    let before = config::get(db, &guild).await?;
    let known = |channel: &str| before.channel_id.as_deref() == Some(channel) && before.panel_message_id.is_some();
    let stored = |channel: &str| {
        if known(channel) { panel::stored(&guild, before.panel_message_id.as_deref()) } else { panel::Stored::None }
    };
    let check = match salon {
        Some(channel_id) => {
            let (channel, levels) = (channel_id.to_string(), permissions::service::levels(db, &guild).await?);
            let consult = Perm::EncyclopedieConsulter;
            Some(ChannelCheck {
                bot_problem: panel::rights_problem(&ix.ctx, channel_id, stored(&channel)).map(|p| p.for_discord()),
                everyone_sees: crate::modules::stats::panel::everyone_sees(&ix.ctx, guild_id, channel_id),
                consult: levels.get(consult.key()).copied().unwrap_or(consult.default_level()),
                channel,
            })
        }
        None => None,
    };
    let text = match config::plan(&before, check.as_ref(), stop) {
        Plan::Show => config_text(&ix.ctx, guild_id, &before),
        Plan::Refuse(reason) => format!("⚠️ {reason}"),
        Plan::Stop { old } => {
            config::set_channel(db, &guild, None, DbTime::now()).await?;
            if let Some((channel, message)) = old {
                panel::remove(&ix.ctx, &guild, &channel, &message).await;
            }
            journal(ix, options).await;
            "Panneau du matériel retiré. `/encyclopedie wiki` reste là.".to_owned()
        }
        Plan::Set { channel, old, warning } => {
            let update = known(&channel);
            config::set_channel(db, &guild, Some(&channel), DbTime::now()).await?;
            if let Some((old_channel, message)) = old {
                panel::remove(&ix.ctx, &guild, &old_channel, &message).await;
            }
            journal(ix, options).await;
            let mut text = match panel::publish_locked(&ix.ctx, &guild, true).await {
                Ok(Published::Posted | Published::Unchanged) => {
                    format!("✅ Panneau du matériel publié dans <#{channel}> : il suit ROB RUN Wiki, relu chaque jour.")
                }
                Ok(Published::Blocked(problem)) => {
                    format!("⚠️ Salon enregistré, mais le panneau n'est pas publié. {}", problem.for_discord())
                }
                Ok(Published::NoPanel) => {
                    "⚠️ Le salon a changé pendant la publication : relance la commande.".to_owned()
                }
                Err(error) => {
                    tracing::warn!(%guild, ?error, "panneau du wiki : première publication impossible");
                    let refused = rights::refused(&ix.ctx, config::WHAT, &channel, update, &error);
                    format!("⚠️ Salon enregistré. {}", refused.for_discord())
                }
            };
            if let Some(warning) = warning {
                text.push_str(&format!("\n⚠️ {warning}"));
            }
            text
        }
    };
    say(ix, text).await
}

/// Réglage écrit par `/config wiki`, au journal du staff.
async fn journal(ix: &Ix, options: &Options) {
    audit::record(ix, Entry::new(Action::Config, None, format!("**wiki** — {}", options.summary()))).await;
}

/// Réglage affiché par `/config wiki` sans option.
fn config_text(ctx: &crate::context::Ctx, guild_id: Id<GuildMarker>, settings: &config::WikiConfig) -> String {
    let Some(channel) = settings.channel_id.as_deref() else {
        return "Panneau du matériel des braquages : aucun (`/config wiki salon:#…`).".to_owned();
    };
    let stored = panel::stored(&guild_id.to_string(), settings.panel_message_id.as_deref());
    let problem = crate::discord::messages::parse_id(channel).and_then(|id| panel::blocker(ctx, guild_id, id, stored));
    match problem {
        Some(problem) => format!("Panneau du matériel des braquages : <#{channel}>\n⚠️ {}", problem.for_discord()),
        None => format!("Panneau du matériel des braquages : <#{channel}>, tenu à jour depuis ROB RUN Wiki."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::wiki::{Kind, tests::target};

    fn one(found: Found<'_>) -> Option<&Target> {
        match found {
            Found::One(target) => Some(target),
            _ => None,
        }
    }

    #[test]
    fn a_target_is_found_by_its_path_or_its_typed_name() {
        let targets = [
            target("buildings/a", Kind::Building, "Looty Bay Bank", Vec::new()),
            target("robberies/b", Kind::Heist, "Gold Vault Heist", Vec::new()),
        ];
        assert_eq!(one(find(&targets, "robberies/b")).map(|t| t.name.as_str()), Some("Gold Vault Heist"));
        assert_eq!(one(find(&targets, " looty bay bank ")).map(|t| t.slug.as_str()), Some("buildings/a"));
        assert!(one(find(&targets, "nothing")).is_none());
        assert_eq!(choice_label(&targets[0]), "Looty Bay Bank — Downtown");
        // Noms gardés échappés en base : tapés et proposés sans les barres obliques.
        let escaped = [target("buildings/c", Kind::Building, "Joe's \\*Bar\\*", Vec::new())];
        assert_eq!(one(find(&escaped, "joe's *bar*")).map(|t| t.slug.as_str()), Some("buildings/c"));
        assert_eq!(choice_label(&escaped[0]), "Joe's *Bar* — Downtown");
    }

    #[test]
    fn homonyms_are_told_apart_in_the_autocompletion() {
        let mut targets = [
            target("buildings/city_mini_market_east", Kind::Building, "Convenience Store", Vec::new()),
            target("buildings/city_mini_market_west", Kind::Building, "Convenience Store", Vec::new()),
        ];
        crate::modules::wiki::homonyms::qualify(&mut targets);
        assert_eq!(choice_label(&targets[0]), "Convenience Store (Est) — Downtown");
        assert_eq!(choice_label(&targets[1]), "Convenience Store (Ouest) — Downtown");
    }

    // Relecture : un nom tapé qui désigne plusieurs cibles ne choisit plus la
    // première ; la réponse les liste, quartier compris.
    #[test]
    fn a_typed_name_shared_by_several_targets_lists_them_with_their_district() {
        let store = |slug: &str, district: &str| {
            let mut t = target(slug, Kind::Building, "Convenience Store", Vec::new());
            t.district = Some(district.to_owned());
            t
        };
        let mut targets = vec![
            store("buildings/city_mini_market_east", "Downtown"),
            store("buildings/city_mini_market_west", "Downtown"),
            store("buildings/beach_mini_market_east", "Sunny Beach"),
            store("buildings/beach_mini_market_west", "Sunny Beach"),
            target("buildings/island_bank", Kind::Building, "Île Bank", Vec::new()),
        ];
        crate::modules::wiki::homonyms::qualify(&mut targets);
        let slug = |found: Found| match found {
            Found::One(t) => t.slug.clone(),
            other => panic!("une cible attendue : {other:?}"),
        };
        assert_eq!(slug(find(&targets, "Convenience Store (Ouest) — Downtown")), "buildings/city_mini_market_west");
        assert_eq!(slug(find(&targets, " convenience store (est) — sunny beach ")), "buildings/beach_mini_market_east");
        assert_eq!(slug(find(&targets, "buildings/city_mini_market_east")), "buildings/city_mini_market_east");
        assert_eq!(slug(find(&targets, "ÎLE BANK")), "buildings/island_bank", "minuscules hors ASCII aussi");
        assert!(matches!(find(&targets, "nothing"), Found::Missing));

        let Found::Several(same_label) = find(&targets, "Convenience Store (Est)") else {
            panic!("deux quartiers, même libellé : ambigu")
        };
        assert_eq!(
            ambiguous(&same_label),
            "Plusieurs cibles portent ce nom :\n- Convenience Store (Est) — Downtown\n- Convenience Store (Est) — Sunny \
             Beach\nChoisis-la dans la liste proposée."
        );
        let Found::Several(by_name) = find(&targets, "convenience store") else { panic!("nom seul : ambigu") };
        assert_eq!(by_name.len(), 4);
    }
    // Relecture #30, point 4 : le nom seul de la page est accepté, et la
    // réponse ambiguë reprend les libellés de l'autocomplétion.
    #[test]
    fn the_bare_page_name_is_accepted_and_the_ambiguity_uses_the_autocompletion_labels() {
        let mut targets = vec![
            target("buildings/shop_alpha", Kind::Building, "Shop", Vec::new()),
            target("buildings/shop_beta", Kind::Building, "Shop", Vec::new()),
            target("buildings/odd", Kind::Building, "Joe's \\*Bar\\*", Vec::new()),
        ];
        crate::modules::wiki::homonyms::qualify(&mut targets);
        assert_eq!(one(find(&targets, " SHOP_BETA ")).map(|t| t.slug.as_str()), Some("buildings/shop_beta"));
        let Found::Several(shops) = find(&targets, "shop") else { panic!("nom seul : ambigu") };
        assert_eq!(
            ambiguous(&shops),
            "Plusieurs cibles portent ce nom :\n- Shop (n° 1) — Downtown\n- Shop (n° 2) — Downtown\nChoisis-la dans la \
             liste proposée."
        );
        assert_eq!(ambiguous(&[&targets[2]]).lines().nth(1), Some("- Joe's \\*Bar\\* — Downtown"), "inerte");
    }
}
