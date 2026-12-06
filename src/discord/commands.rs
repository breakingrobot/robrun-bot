//! Déclaration des slash commands et aiguillage des interactions.

use crate::{
    context::{Context, Ctx},
    discord::{interaction::Ix, options::Options},
    util::ids::decode_custom_id,
};
use anyhow::Result;
use twilight_model::application::{
    command::{Command, CommandType},
    interaction::{
        Interaction, InteractionData, InteractionType,
        modal::{ModalInteractionComponent, ModalInteractionData},
    },
};

pub fn definitions(with_tickets: bool) -> Vec<Command> {
    let mut commands = vec![super::admin::config_definition()];
    commands.push(crate::modules::cycle::commands::definition());
    commands.push(crate::modules::steam::commands::definition());
    commands.extend(super::context_menus::definitions(with_tickets));
    commands.push(crate::modules::equipes::commands::definition());
    commands.push(crate::modules::ops::commands::definition());
    commands.push(crate::modules::raid::commands::definition());
    commands.push(crate::modules::minuteurs::commands::definition());
    commands.push(crate::modules::mates::commands::definition());
    commands.push(crate::modules::notifications::commands::definition());
    commands.push(crate::modules::sanctions::commands::definition());
    commands.push(crate::modules::encyclopedie::commands::definition());
    commands.push(crate::modules::aide::definition());
    commands.push(crate::modules::cibles::commands::definition());
    commands.push(crate::modules::clans::commands::definition());
    commands.push(crate::modules::bonsplans::commands::definition());
    commands.push(crate::modules::annonces::commands::definition());
    commands.push(crate::modules::stats::commands::definition());
    commands.push(crate::modules::infos::commands::definition());
    commands
}

/// Enregistre les commandes : par guilde si une liste blanche est définie
/// (disponibles immédiatement), sinon globalement.
pub async fn deploy(ctx: &Ctx) -> Result<()> {
    let commands = definitions(ctx.modmail.is_some());
    let client = ctx.interaction();
    if ctx.config.guild_whitelist.is_empty() {
        client.set_global_commands(&commands).await?;
        tracing::info!(count = commands.len(), "commandes déployées globalement (aucune liste blanche)");
    } else {
        for guild_id in &ctx.config.guild_whitelist {
            client.set_guild_commands(*guild_id, &commands).await?;
            tracing::info!(count = commands.len(), %guild_id, "commandes déployées sur la guilde");
        }
    }
    Ok(())
}

pub async fn dispatch(ctx: Context, interaction: Interaction) {
    let is_autocomplete = interaction.kind == InteractionType::ApplicationCommandAutocomplete;
    let ix = Ix::new(ctx, interaction);
    if let Err(error) = route(&ix).await {
        let reference = error_reference();
        tracing::error!(%reference, error = ?error, "erreur lors du traitement d'une interaction");
        if !is_autocomplete {
            // L'interaction a pu expirer ou déjà recevoir une réponse : rien à faire.
            let _ = ix.notify(error_message(&reference)).await;
        }
    }
}

/// Courte référence d'erreur, écrite dans le journal du bot et montrée à la
/// personne : un admin y retrouve l'erreur exacte. Sans 0/O ni 1/I.
pub fn error_reference() -> String {
    use rand::Rng as _;
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut rng = rand::rng();
    (0..6).map(|_| ALPHABET[rng.random_range(0..ALPHABET.len())] as char).collect()
}

pub fn error_message(reference: &str) -> String {
    format!("Une erreur est survenue. Réessaie ; si ça continue, donne la référence `{reference}` à un admin.")
}

async fn route(ix: &Ix) -> Result<()> {
    let Some(data) = ix.interaction.data.as_ref() else {
        return Ok(());
    };

    match (ix.interaction.kind, data) {
        (InteractionType::ApplicationCommand, InteractionData::ApplicationCommand(command))
            if command.kind != CommandType::ChatInput =>
        {
            super::context_menus::handle(ix, command).await
        }
        (InteractionType::ApplicationCommand, InteractionData::ApplicationCommand(command)) => {
            let options = Options::parse(command);
            match command.name.as_str() {
                "config" => super::admin::handle_config(ix, &options).await,
                "cycle" => crate::modules::cycle::commands::handle(ix, &options).await,
                "steam" => crate::modules::steam::commands::handle(ix, &options).await,
                "equipe" => crate::modules::equipes::commands::handle(ix, &options).await,
                "op" => crate::modules::ops::commands::handle(ix, &options).await,
                "raid" => crate::modules::raid::commands::handle(ix, &options).await,
                "minuteur" => crate::modules::minuteurs::commands::handle(ix, &options).await,
                "mates" => crate::modules::mates::commands::handle(ix, &options).await,
                "notifications" => crate::modules::notifications::commands::handle(ix, &options).await,
                "sanction" => crate::modules::sanctions::commands::handle(ix, &options).await,
                "encyclopedie" => crate::modules::encyclopedie::commands::handle(ix, &options).await,
                "aide" => crate::modules::aide::handle(ix).await,
                "cible" => crate::modules::cibles::commands::handle(ix, &options).await,
                "clan" => crate::modules::clans::commands::handle(ix, &options).await,
                "bonplan" => crate::modules::bonsplans::commands::handle(ix, &options).await,
                "annonces" => crate::modules::annonces::commands::handle(ix, &options).await,
                "stats" => crate::modules::stats::commands::handle(ix, &options).await,
                "infos" => crate::modules::infos::commands::handle(ix, &options).await,
                _ => Ok(()),
            }
        }
        (InteractionType::ApplicationCommandAutocomplete, InteractionData::ApplicationCommand(command)) => {
            let options = Options::parse(command);
            match command.name.as_str() {
                "config" if options.sub() == "permission" => {
                    crate::modules::permissions::commands::autocomplete(ix, &options).await
                }
                "cycle" => crate::modules::cycle::commands::autocomplete(ix, &options).await,
                "equipe" => crate::modules::equipes::commands::autocomplete(ix, &options).await,
                "op" => crate::modules::ops::commands::autocomplete(ix, &options).await,
                "raid" => crate::modules::raid::commands::autocomplete(ix, &options).await,
                "cible" => crate::modules::cibles::commands::autocomplete(ix, &options).await,
                "clan" => crate::modules::clans::commands::autocomplete(ix, &options).await,
                "minuteur" => crate::modules::minuteurs::commands::autocomplete(ix, &options).await,
                "mates" => crate::modules::mates::commands::autocomplete(ix, &options).await,
                "sanction" => crate::modules::sanctions::commands::autocomplete(ix, &options).await,
                "encyclopedie" => crate::modules::encyclopedie::commands::autocomplete(ix, &options).await,
                "bonplan" => crate::modules::bonsplans::commands::autocomplete(ix, &options).await,
                "annonces" => crate::modules::annonces::commands::autocomplete(ix, &options).await,
                "stats" => crate::modules::stats::commands::autocomplete(ix, &options).await,
                _ => ix.autocomplete(Vec::new()).await,
            }
        }
        (InteractionType::MessageComponent, InteractionData::MessageComponent(component)) => {
            let Some(custom_id) = decode_custom_id(&component.custom_id) else {
                return Ok(());
            };
            match custom_id.namespace {
                crate::modmail::buttons::NAMESPACE => crate::modmail::buttons::button(ix, &custom_id).await,
                crate::modules::cycle::panel::NAMESPACE => {
                    crate::modules::cycle::interactions::component(ix, &custom_id, component).await
                }
                crate::modules::steam::interactions::NAMESPACE => {
                    crate::modules::steam::interactions::button(ix, &custom_id).await
                }
                crate::modules::installation::NAMESPACE => {
                    crate::modules::installation::component(ix, &custom_id, component).await
                }
                crate::modules::equipes::interactions::NAMESPACE => {
                    crate::modules::equipes::interactions::component(ix, &custom_id, component).await
                }
                crate::modules::ops::views::NAMESPACE => {
                    crate::modules::ops::interactions::component(ix, &custom_id, component).await
                }
                crate::modules::raid::views::NAMESPACE => {
                    crate::modules::raid::interactions::component(ix, &custom_id, component).await
                }
                crate::modules::cibles::views::NAMESPACE => {
                    crate::modules::cibles::interactions::component(ix, &custom_id, component).await
                }
                crate::modules::minuteurs::views::NAMESPACE => {
                    crate::modules::minuteurs::interactions::component(ix, &custom_id, component).await
                }
                crate::modules::mates::views::NAMESPACE => {
                    crate::modules::mates::interactions::component(ix, &custom_id, component).await
                }
                crate::modules::encyclopedie::views::NAMESPACE => {
                    crate::modules::encyclopedie::interactions::component(ix, &custom_id).await
                }
                crate::modules::bonsplans::views::NAMESPACE => {
                    crate::modules::bonsplans::interactions::component(ix, &custom_id, component).await
                }
                crate::modules::infos::views::NAMESPACE => {
                    crate::modules::infos::interactions::component(ix, &custom_id).await
                }
                crate::modules::stats::views::NAMESPACE => {
                    crate::modules::stats::interactions::component(ix, &custom_id).await
                }
                crate::modules::wiki::views::NAMESPACE => {
                    crate::modules::wiki::interactions::component(ix, &custom_id, component).await
                }
                _ => Ok(()),
            }
        }
        (InteractionType::ModalSubmit, InteractionData::ModalSubmit(modal)) => {
            let Some(custom_id) = decode_custom_id(&modal.custom_id) else {
                return Ok(());
            };
            match (custom_id.namespace, custom_id.action) {
                (crate::modules::equipes::interactions::NAMESPACE, _) => {
                    crate::modules::equipes::interactions::modal(ix, &custom_id, modal).await
                }
                (crate::modmail::buttons::NAMESPACE, "reply-modal") => {
                    crate::modmail::buttons::modal(ix, &custom_id, modal).await
                }
                (crate::modules::cycle::panel::NAMESPACE, _) => {
                    crate::modules::cycle::interactions::modal(ix, &custom_id, modal).await
                }
                (crate::modules::ops::views::NAMESPACE, _) => {
                    crate::modules::ops::interactions::modal(ix, &custom_id, modal).await
                }
                (crate::modules::raid::views::NAMESPACE, _) => {
                    crate::modules::raid::interactions::modal(ix, &custom_id, modal).await
                }
                (crate::modules::cibles::views::NAMESPACE, _) => {
                    crate::modules::cibles::interactions::modal(ix, &custom_id, modal).await
                }
                (crate::modules::minuteurs::views::NAMESPACE, _) => {
                    crate::modules::minuteurs::interactions::modal(ix, &custom_id, modal).await
                }
                (crate::modules::mates::views::NAMESPACE, _) => {
                    crate::modules::mates::interactions::modal(ix, &custom_id, modal).await
                }
                (crate::modules::bonsplans::views::NAMESPACE, _) => {
                    crate::modules::bonsplans::interactions::modal(ix, &custom_id, modal).await
                }
                (crate::modules::annonces::views::NAMESPACE, _) => {
                    crate::modules::annonces::interactions::modal(ix, &custom_id, modal).await
                }
                (crate::modules::infos::views::NAMESPACE, _) => {
                    crate::modules::infos::interactions::modal(ix, &custom_id, modal).await
                }
                (crate::modules::stats::views::NAMESPACE, _) => {
                    crate::modules::stats::interactions::modal(ix, &custom_id, modal).await
                }
                _ => Ok(()),
            }
        }
        _ => Ok(()),
    }
}

fn find_component<'a>(
    components: &'a [ModalInteractionComponent],
    custom_id: &str,
) -> Option<&'a ModalInteractionComponent> {
    components.iter().find_map(|component| match component {
        ModalInteractionComponent::Label(label) => find_component(std::slice::from_ref(&label.component), custom_id),
        ModalInteractionComponent::ActionRow(row) => find_component(&row.components, custom_id),
        ModalInteractionComponent::TextInput(input) if input.custom_id == custom_id => Some(component),
        ModalInteractionComponent::StringSelect(select) if select.custom_id == custom_id => Some(component),
        _ => None,
    })
}

/// Valeur d'un champ texte de modal (`""` si absent).
pub fn modal_text(modal: &ModalInteractionData, custom_id: &str) -> String {
    match find_component(&modal.components, custom_id) {
        Some(ModalInteractionComponent::TextInput(input)) => input.value.clone(),
        _ => String::new(),
    }
}

/// Valeurs choisies dans un menu déroulant de modal.
pub fn modal_select(modal: &ModalInteractionData, custom_id: &str) -> Vec<String> {
    match find_component(&modal.components, custom_id) {
        Some(ModalInteractionComponent::StringSelect(select)) => select.values.clone(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::{definitions, error_message, error_reference};

    #[test]
    fn error_references_are_short_and_readable() {
        let reference = error_reference();
        assert_eq!(reference.len(), 6);
        assert!(reference.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()));
        assert!(!reference.contains(['0', 'O', '1', 'I']));
        assert!(error_message("AB23CD").contains("donne la référence `AB23CD` à un admin"));
    }
    use twilight_validate::command::command;

    /// Discord refuse tout le lot si une seule commande dépasse ses limites.
    #[test]
    fn command_definitions_are_valid() {
        for with_tickets in [false, true] {
            for definition in definitions(with_tickets) {
                command(&definition).unwrap_or_else(|error| panic!("{} : {error}", definition.name));
            }
        }
    }
}
