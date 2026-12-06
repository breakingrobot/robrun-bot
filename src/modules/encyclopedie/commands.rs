//! `/encyclopedie` : fiches (braquage, objet, troc, clé, carte) et
//! calculateurs (revente, prison, décodeurs, blanchiment, rentabilité).
//! Les fiches se corrigent sur le site (`encyclopedie.modifier`) ; Discord les
//! consulte. Une fiche de braquage porte le bouton « Lancer en op », et le
//! matériel selon ROB RUN Wiki quand le wiki décrit le même lieu (`wiki`).

use super::{Kind, decoder_plan, defense_total, jail, service, views};
use crate::{
    discord::{
        components::{ButtonExt as _, button, row},
        interaction::{GUILD_ONLY, Ix, Reply, choice},
        options::Options,
        site,
    },
    modules::{
        permissions::{self, Perm},
        wiki,
    },
    util::format::{MESSAGE_LIMIT, truncate},
};
use anyhow::Result;
use twilight_model::{
    application::{
        command::{Command, CommandType},
        interaction::InteractionContextType,
    },
    channel::message::{Component, component::ButtonStyle},
};
use twilight_util::builder::command::{
    BooleanBuilder, CommandBuilder, IntegerBuilder, StringBuilder, SubCommandBuilder,
};

/// Argent saisi : 10 milliards au plus.
const MONEY_MAX: i64 = 10_000_000_000;

pub fn definition() -> Command {
    let players = || IntegerBuilder::new("joueurs", "Joueurs dans le groupe (défaut 3)").min_value(1).max_value(3);
    let count = |name: &str, description: &str| IntegerBuilder::new(name, description).min_value(0).max_value(50);
    CommandBuilder::new(
        "encyclopedie",
        "Encyclopédie du jeu : braquages, revente, clés, calculateurs",
        CommandType::ChatInput,
    )
    .contexts([InteractionContextType::Guild])
    .option(
        SubCommandBuilder::new("braquage", "Butin, temps, matériel et rentabilité d'un braquage")
            .option(StringBuilder::new("cible", "Braquage").required(true).autocomplete(true))
            .option(players()),
    )
    .option(crate::modules::wiki::commands::subcommand())
    .option(
        SubCommandBuilder::new("fiche", "Fiche d'un objet, d'un troc de Lenny, d'une clé ou d'une carte")
            .option(StringBuilder::new("nom", "Fiche").required(true).autocomplete(true)),
    )
    .option(
        SubCommandBuilder::new("revente", "Prix de revente d'un objet selon ta notoriété")
            .option(StringBuilder::new("objet", "Objet").required(true).autocomplete(true))
            .option(IntegerBuilder::new("quantite", "Quantité (défaut 1)").min_value(1).max_value(1000))
            .option(IntegerBuilder::new("notoriete", "Niveau de notoriété, 1 à 5 (défaut 1)").min_value(1).max_value(5))
            .option(BooleanBuilder::new("cargo", "Oui : multiplicateur du cargo (défaut : objets volés)")),
    )
    .option(
        SubCommandBuilder::new("prison", "Années de prison pour l'argent que tu auras au wipe").option(
            IntegerBuilder::new("argent", "Argent possédé, en $").required(true).min_value(0).max_value(MONEY_MAX),
        ),
    )
    .option(
        SubCommandBuilder::new("decodeurs", "Décodeurs à poser pour faire tomber une défense")
            .option(
                IntegerBuilder::new("defense", "Défense nue du bâtiment").required(true).min_value(0).max_value(500),
            )
            .option(count("fusibles_1", "Fusibles I posés"))
            .option(count("fusibles_2", "Fusibles II posés"))
            .option(count("fusibles_3", "Fusibles III posés"))
            .option(count("decodeurs_1", "Décodeurs I que tu as (vide : sans limite)"))
            .option(count("decodeurs_2", "Décodeurs II que tu as (vide : sans limite)"))
            .option(count("decodeurs_3", "Décodeurs III que tu as (vide : sans limite)")),
    )
    .option(SubCommandBuilder::new("blanchiment", "Temps pour blanchir un montant au bureau").option(
        IntegerBuilder::new("montant", "Montant à blanchir, en $").required(true).min_value(1).max_value(MONEY_MAX),
    ))
    .option(SubCommandBuilder::new("rentabilite", "Braquages classés par dollars par minute").option(players()))
    .build()
}

pub async fn handle(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else { return Ok(()) };
    if !permissions::require(ix, Perm::EncyclopedieConsulter).await? {
        return Ok(());
    }
    let db = &ix.ctx.db;
    let players = options.integer("joueurs").unwrap_or(3);
    let text = match options.sub() {
        "braquage" => {
            let id = options.string("cible").unwrap_or_default();
            return match find(ix, &guild, &id, Some(Kind::Braquage)).await? {
                Some(fiche) => show_heist(ix, &guild, &fiche, players).await,
                None => say(ix, NOT_FOUND).await,
            };
        }
        "wiki" => return crate::modules::wiki::commands::show(ix, options).await,
        "fiche" => {
            let id = options.string("nom").unwrap_or_default();
            let Some(fiche) = find(ix, &guild, &id, None).await? else { return say(ix, NOT_FOUND).await };
            if fiche.kind() == Kind::Braquage {
                return show_heist(ix, &guild, &fiche, players).await;
            }
            let all = service::fiches(db, &guild).await?;
            views::fiche(&fiche, &views::heists_using(&all, &fiche.name))
        }
        "revente" => {
            let id = options.string("objet").unwrap_or_default();
            let Some(fiche) = find(ix, &guild, &id, Some(Kind::Objet)).await? else { return say(ix, NOT_FOUND).await };
            let bareme = service::bareme(db, &guild).await?.bareme;
            let quantity = options.integer("quantite").unwrap_or(1);
            let cargo = options.boolean("cargo").unwrap_or(false);
            views::resale(&fiche, quantity, options.integer("notoriete").unwrap_or(1), cargo, &bareme)
        }
        "prison" => {
            let money = options.integer("argent").unwrap_or_default();
            views::jail(money, jail(money))
        }
        "decodeurs" => {
            let bareme = service::bareme(db, &guild).await?.bareme;
            let n = |name: &str| options.integer(name);
            let fuses = [n("fusibles_1"), n("fusibles_2"), n("fusibles_3")].map(Option::unwrap_or_default);
            let defense = defense_total(n("defense").unwrap_or_default(), fuses, &bareme);
            // Palier laissé vide : sans limite.
            let available = [n("decodeurs_1"), n("decodeurs_2"), n("decodeurs_3")];
            views::decoders(defense, decoder_plan(defense, available, &bareme))
        }
        "blanchiment" => {
            let bareme = service::bareme(db, &guild).await?.bareme;
            views::laundering(options.integer("montant").unwrap_or_default(), &bareme)
        }
        "rentabilite" => views::ranking(&service::fiches(db, &guild).await?, players),
        _ => return Ok(()),
    };
    reply_with_site(ix, &guild, text, Vec::new()).await
}

const NOT_FOUND: &str = "Fiche introuvable : choisis-la dans la liste proposée (`/encyclopedie`).";

/// Fiche choisie dans l'autocomplétion (identifiant) ou tapée (nom), bornée au serveur.
async fn find(ix: &Ix, guild: &str, typed: &str, kind: Option<Kind>) -> Result<Option<service::Fiche>> {
    let typed = typed.trim();
    let fiches = service::fiches(&ix.ctx.db, guild).await?;
    Ok(fiches
        .into_iter()
        .filter(|f| kind.is_none_or(|k| f.kind() == k))
        .find(|f| f.id == typed || f.name.eq_ignore_ascii_case(typed)))
}

/// Fiche d'un braquage ; « Lancer en op » seulement avec `op.creer`, comme sur le site.
/// Si ROB RUN Wiki décrit le même lieu, son matériel s'affiche à côté (« Selon
/// ROB RUN Wiki », crédits et lien), sans rien changer à la fiche du staff.
async fn show_heist(ix: &Ix, guild: &str, fiche: &service::Fiche, players: i64) -> Result<()> {
    let mut buttons = Vec::new();
    if permissions::can(ix, Perm::OpCreer).await? {
        let launch = button(views::cid("op", &fiche.id), "Lancer en op", ButtonStyle::Primary).with_emoji("📅");
        buttons.push(Component::Button(launch));
    }
    let mut text = views::heist(fiche, players);
    let targets = wiki::service::targets(&ix.ctx.db).await?;
    let matching = wiki::matching(&targets, &fiche.name);
    if let Some(note) = wiki::views::encyclopedia_note(&matching) {
        // La fiche cède la place à l'encart : ses crédits ne sont jamais tronqués.
        text = format!(
            "{}\n{note}",
            truncate(&text, MESSAGE_LIMIT.saturating_sub(note.encode_utf16().count() + 1).max(1))
        );
        // Une page par ligne citée (« Lancer en op » et « Ouvrir sur le site » complètent la ligne de cinq).
        let links = matching.iter().take(wiki::views::WIKI_LINKS_MAX);
        buttons.extend(links.map(|t| wiki::views::wiki_button(&t.url)));
    }
    reply_with_site(ix, guild, text, buttons).await
}

/// Réponse éphémère avec ses boutons et « Ouvrir sur le site ».
async fn reply_with_site(ix: &Ix, guild: &str, text: String, mut buttons: Vec<Component>) -> Result<()> {
    if let Some(guild_id) = crate::discord::messages::parse_id(guild) {
        buttons.extend(site::button(&ix.ctx, guild_id, site::Page::Encyclopedie));
    }
    let mut reply = Reply::ephemeral(truncate(&text, MESSAGE_LIMIT));
    if !buttons.is_empty() {
        reply = reply.with_components(vec![row(buttons)]);
    }
    ix.reply(reply).await
}

/// Braquages (`cible`), objets (`objet`), toute fiche hors braquage (`nom`).
pub async fn autocomplete(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.autocomplete(Vec::new()).await;
    };
    // `/encyclopedie wiki cible:` : les cibles du wiki, pas les fiches du serveur.
    if options.sub() == "wiki" {
        return wiki::commands::autocomplete(ix, options).await;
    }
    if !permissions::can(ix, Perm::EncyclopedieConsulter).await? {
        return ix.autocomplete(Vec::new()).await;
    }
    let (field, typed) = options.focused.clone().unwrap_or_default();
    let typed = typed.to_lowercase();
    let wanted = |kind: Kind| match field.as_str() {
        "cible" => kind == Kind::Braquage,
        "objet" => kind == Kind::Objet,
        _ => kind != Kind::Braquage,
    };
    let choices = service::fiches(&ix.ctx.db, &guild_id.to_string())
        .await?
        .into_iter()
        .filter(|f| wanted(f.kind()) && f.name.to_lowercase().contains(&typed))
        .take(25)
        .map(|f| {
            let label = if field == "nom" { format!("{} — {}", f.name, f.kind().label()) } else { f.name.clone() };
            choice(&truncate(&label, 100), f.id)
        })
        .collect();
    ix.autocomplete(choices).await
}

async fn say(ix: &Ix, text: &str) -> Result<()> {
    ix.reply(Reply::ephemeral(text)).await
}

/// Serveur de l'interaction, ou réponse « en serveur uniquement ».
pub async fn guild_of(ix: &Ix) -> Result<Option<String>> {
    match ix.guild_id() {
        Some(guild_id) => Ok(Some(guild_id.to_string())),
        None => ix.reply(Reply::ephemeral(GUILD_ONLY)).await.map(|()| None),
    }
}
