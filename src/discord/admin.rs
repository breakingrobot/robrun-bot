//! `/config` : réglages de chaque module, réservés à « Gérer le serveur ».
//!
//! Discord n'applique une permission par défaut qu'à une commande entière : les
//! réglages de tous les modules sont donc regroupés ici. Les admins du serveur
//! peuvent ajuster la visibilité dans *Paramètres → Intégrations*.

use super::{
    interaction::{GUILD_ONLY, Ix, Reply},
    options::Options,
};
use crate::modules::audit::{self, Action, Entry};
use anyhow::Result;
use twilight_model::{
    application::{
        command::{Command, CommandType},
        interaction::InteractionContextType,
    },
    guild::Permissions,
};
use twilight_util::builder::command::CommandBuilder;

pub fn config_definition() -> Command {
    CommandBuilder::new("config", "Réglages des modules (sans option : affiche les réglages)", CommandType::ChatInput)
        .default_member_permissions(Permissions::MANAGE_GUILD)
        .contexts([InteractionContextType::Guild])
        .option(crate::modules::permissions::commands::config_subcommand())
        .option(audit::config_subcommand())
        .option(crate::modules::status::config_subcommand())
        .option(crate::modules::installation::config_subcommand())
        .option(crate::modules::cycle::commands::config_subcommand())
        .option(crate::modules::steam::commands::config_subcommand())
        .option(crate::modules::equipes::commands::config_subcommand())
        .option(crate::modules::vocaux::config_subcommand())
        .option(crate::modules::ops::commands::config_subcommand())
        .option(crate::modules::raid::commands::config_subcommand())
        .option(crate::modules::cibles::commands::config_subcommand())
        .option(crate::modules::minuteurs::commands::config_subcommand())
        .option(crate::modules::mates::commands::config_subcommand())
        .option(crate::modules::sanctions::commands::config_subcommand())
        .option(crate::modules::bonsplans::commands::config_subcommand())
        .option(crate::modules::annonces::commands::config_subcommand())
        .option(crate::modules::accueil::commands::config_subcommand())
        .option(crate::modules::infos::commands::config_subcommand())
        .option(crate::modules::stats::commands::config_subcommand())
        .option(crate::modules::wiki::commands::config_subcommand())
        .build()
}

pub async fn handle_config(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else {
        return ix.reply(Reply::ephemeral(GUILD_ONLY)).await;
    };
    let guild = guild_id.to_string();
    // L'accueil a son propre droit (`accueil.regler`) et journalise lui-même ses réglages.
    if options.sub() == "accueil" {
        return crate::modules::accueil::commands::config(ix, options).await;
    }
    // Les stats journalisent elles-mêmes ce qu'elles écrivent (pas un refus ni un affichage).
    if options.sub() == "stats" {
        return crate::modules::stats::commands::config(ix, options).await;
    }
    // Le panneau du wiki aussi (même logique que celui des classements).
    if options.sub() == "wiki" {
        return crate::modules::wiki::commands::config(ix, options).await;
    }
    let result = match options.sub() {
        "journal" => audit::config(ix, options).await,
        "permission" => crate::modules::permissions::commands::config(ix, options, &guild).await,
        "etat" => crate::modules::status::command(ix).await,
        "installer" => crate::modules::installation::command(ix).await,
        "cycle" => crate::modules::cycle::commands::config(ix, options).await,
        "steam" => crate::modules::steam::commands::config(ix, options).await,
        "equipes" => crate::modules::equipes::commands::config(ix, options).await,
        "vocal" => crate::modules::vocaux::config(ix, options).await,
        "ops" => crate::modules::ops::commands::config(ix, options).await,
        "raid" => crate::modules::raid::commands::config(ix, options).await,
        "cibles" => crate::modules::cibles::commands::config(ix, options).await,
        "minuteurs" => crate::modules::minuteurs::commands::config(ix, options).await,
        "mates" => crate::modules::mates::commands::config(ix, options).await,
        "sanctions" => crate::modules::sanctions::commands::config(ix, options).await,
        "bonsplans" => crate::modules::bonsplans::commands::config(ix, options).await,
        "annonces" => crate::modules::annonces::commands::config(ix, options).await,
        "infos" => crate::modules::infos::commands::config(ix, options).await,
        _ => Ok(()),
    };
    // Sans option, la commande ne fait qu'afficher : rien à journaliser.
    let summary = options.summary();
    if result.is_ok() && !summary.is_empty() && ix.has_permission(Permissions::MANAGE_GUILD) {
        audit::record(ix, Entry::new(Action::Config, None, format!("**{}** — {summary}", options.sub()))).await;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Discord refuse une commande de plus de 4000 caractères (noms, descriptions et choix
    /// compris) : `/config` garde de la marge pour les modules à venir.
    #[test]
    fn config_keeps_room_under_the_discord_limit() {
        let total = twilight_validate::command::command_characters(&config_definition());
        assert!(
            total <= 3600,
            "/config compte {total} caractères (limite Discord : 4000, marge exigée : 3600) : raccourcis les \
             descriptions et les choix des sous-commandes"
        );
    }
}
