//! Messages privés du module Steam : accueil, profil privé, coéquipier en jeu.
//! Les textes sont construits sans réseau (testés) ; l'envoi tolère les
//! messages privés fermés.

use super::interactions::NAMESPACE;
use crate::{
    context::Ctx,
    discord::{
        components::{self, ButtonExt as _},
        embed::EmbedBuilder,
        messages::{self, Outgoing, is_forbidden, is_rejected},
        site,
    },
    util::ids::encode_custom_id,
};
use anyhow::Result;
use twilight_model::{
    channel::message::{Component, component::ButtonStyle},
    id::{
        Id,
        marker::{GuildMarker, UserMarker},
    },
};

const COLOR: u32 = 0x1b2838;

/// Envoie un message privé. `false` si le membre n'accepte pas les messages
/// privés du bot (cas normal, pas une erreur).
pub async fn send(ctx: &Ctx, user_id: Id<UserMarker>, message: &Outgoing) -> Result<bool> {
    let channel = match ctx.http.create_private_channel(user_id).await {
        Ok(response) => response.model().await?,
        Err(error) if is_rejected(&error) => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    match messages::send(ctx, channel.id, message).await {
        Ok(_) => Ok(true),
        Err(error) => match error.downcast_ref::<twilight_http::Error>() {
            // 403 ou « Cannot send messages to this user » (50007) : messages privés fermés.
            Some(http) if is_forbidden(http) || is_rejected(http) => Ok(false),
            _ => Err(error),
        },
    }
}

/// Bouton vers la connexion Steam du site.
fn link_row(link: Option<String>) -> Vec<Component> {
    link.map(|url| components::row(vec![site::link_button(url, "Lier mon compte Steam")])).into_iter().collect()
}

/// Message d'accueil (et de relance) : pourquoi et comment lier son compte.
/// `link` : adresse de la connexion Steam du site, `None` sans site configuré.
pub fn welcome(guild_name: &str, link: Option<String>, relaunch: bool) -> Outgoing {
    let opening = if relaunch {
        format!("Petit rappel : ton compte Steam n'est toujours pas lié sur **{guild_name}**.")
    } else {
        format!("Bienvenue dans le clan **{guild_name}** !")
    };
    let how = if link.is_some() {
        "Clique sur le bouton ci-dessous : tu te connectes avec Steam sur le site du clan, en un clic. \
         Le bot ne voit jamais ton mot de passe."
    } else {
        "Demande à un lead de lier ton compte avec `/steam lier`."
    };
    let description = format!(
        "{opening}\n\nLie ton compte Steam pour apparaître dans « Qui est en jeu », t'inscrire dans une équipe et \
         ouvrir un vocal à la demande.\n\n{how}\n\nUne fois lié, ton temps de jeu sur ROB RUN est suivi par le bot \
         (sessions de jeu vues sur ton profil Steam public). Tu peux masquer ton compte aux autres membres avec \
         `/steam visible`, et te délier quand tu veux avec `/steam delier`."
    );
    let embed = EmbedBuilder::new().title("🔗 Lie ton compte Steam").color(COLOR).description(description).build();
    Outgoing::embeds(vec![embed]).with_components(link_row(link))
}

/// Marche à suivre pour rendre public un profil Steam et ses détails de jeu
/// (message « profil privé », temps total Steam de `/steam profil`).
pub fn privacy_steps(profile_url: &str) -> String {
    format!(
        "**Pour le rendre public :**\n\
         1. Ouvre ton profil Steam : {profile_url}\n\
         2. *Modifier le profil* → *Paramètres de confidentialité*.\n\
         3. Mets **Mon profil** et **Détails du jeu** sur **Public**."
    )
}

/// Marche à suivre quand le profil Steam lié est privé, avec « Revérifier ».
pub fn private_profile(guild_name: &str, guild_id: Id<GuildMarker>, profile_url: &str) -> Outgoing {
    let description = format!(
        "Ton profil Steam est privé : sur **{guild_name}**, le bot ne voit pas quand tu joues à ROB RUN, et ton \
         temps de jeu n'est plus compté.\n\n{}\n\nClique ensuite sur « Revérifier ».",
        privacy_steps(profile_url)
    );
    let embed = EmbedBuilder::new().title("🔒 Profil Steam privé").color(COLOR).description(description).build();
    let recheck = Component::Button(
        components::button(
            encode_custom_id(NAMESPACE, "recheck", &guild_id.to_string(), None),
            "Revérifier",
            ButtonStyle::Primary,
        )
        .with_emoji("🔄"),
    );
    Outgoing::embeds(vec![embed]).with_components(vec![components::row(vec![recheck])])
}

/// « Ton coéquipier est en jeu », pour un abonné.
pub fn teammate_playing(guild_name: &str, teammate_id: &str) -> Outgoing {
    let description = format!(
        "🎮 <@{teammate_id}> vient de lancer ROB RUN.\n\n\
         *Tu reçois ce message car tu es abonné sur **{guild_name}** : `/steam alerte actif:non` pour l'arrêter.*"
    );
    let embed = EmbedBuilder::new().title("Ton équipe se connecte").color(0x57f287).description(description).build();
    Outgoing::embeds(vec![embed])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn description(message: &Outgoing) -> String {
        message.embeds[0].description.clone().unwrap_or_default()
    }

    #[test]
    fn the_welcome_says_playtime_is_tracked_and_how_to_link() {
        let first = welcome("Les Rats", Some("https://bot.example/auth/steam?serveur=1".into()), false);
        assert!(description(&first).starts_with("Bienvenue dans le clan **Les Rats**"));
        assert!(description(&first).contains("temps de jeu sur ROB RUN est suivi"));
        assert_eq!(first.components.len(), 1, "bouton de liaison");
        let relaunch = welcome("Les Rats", None, true);
        assert!(description(&relaunch).starts_with("Petit rappel"));
        assert!(description(&relaunch).contains("`/steam lier`"));
        assert!(relaunch.components.is_empty(), "sans site, pas de bouton");
    }

    #[test]
    fn the_private_profile_notice_carries_a_recheck_button() {
        let message = private_profile("Les Rats", Id::new(10), "https://steamcommunity.com/profiles/1");
        assert!(description(&message).contains("**Détails du jeu** sur **Public**"));
        let Component::ActionRow(row) = &message.components[0] else { panic!("ligne de boutons") };
        let Component::Button(button) = &row.components[0] else { panic!("bouton") };
        assert_eq!(button.custom_id.as_deref(), Some("steam:recheck:10"));
    }
}
