//! `/annonces publier` : options (salon, couleur, image, mention), puis un
//! formulaire titre + texte, puis l'embed publié au nom du bot.

use super::{
    COLORS, Draft, EMBED_BYTES, IMAGE_FIELD, IMAGE_MAX, Mention, TEXT_FIELD, TEXT_MAX, TITLE_FIELD, TITLE_MAX,
    modal_id, parse_color, parse_image, parse_modal_id, publish,
};
use crate::{
    discord::{
        commands::modal_text,
        components::{label, text_input},
        interaction::{GUILD_ONLY, Ix, Reply, choice},
        options::Options,
    },
    modules::{
        audit::{self, Action, Entry},
        permissions::{self, Perm},
    },
    util::{
        format::{MESSAGE_LIMIT, truncate},
        ids::CustomId,
    },
};
use anyhow::Result;
use twilight_model::{
    channel::{
        ChannelType,
        message::{Component, component::TextInputStyle},
    },
    id::{Id, marker::GuildMarker},
};
use twilight_util::builder::{
    command::{ChannelBuilder, RoleBuilder, StringBuilder, SubCommandBuilder},
    embed::EmbedBuilder,
};

pub fn subcommand() -> SubCommandBuilder {
    SubCommandBuilder::new("publier", "Publie une annonce du staff dans un salon (formulaire : titre et texte)")
        .option(
            ChannelBuilder::new("salon", "Salon où publier l'annonce")
                .required(true)
                .channel_types([ChannelType::GuildText, ChannelType::GuildAnnouncement]),
        )
        .option(
            StringBuilder::new("couleur", "Couleur du bandeau : bleu, vert, rouge… ou code #RRGGBB")
                .autocomplete(true)
                .max_length(20),
        )
        .option(StringBuilder::new("image", "Image sous le texte : adresse https://…").max_length(IMAGE_MAX as u16))
        .option(StringBuilder::new("mention", "Qui pinguer (par défaut : personne)").choices([
            ("Aucune", "aucune"),
            ("@here", "here"),
            ("@everyone", "everyone"),
        ]))
        .option(RoleBuilder::new("role", "Rôle à pinguer (à la place de mention:)"))
}

/// Couleurs proposées pendant la saisie de `couleur:` (un code hexadécimal reste accepté).
pub async fn autocomplete_color(ix: &Ix, typed: &str) -> Result<()> {
    let typed = typed.trim().to_lowercase();
    let choices = COLORS
        .iter()
        .filter(|(key, ..)| key.contains(&typed))
        .map(|(key, label, value)| choice(&format!("{label} ({})", super::color_hex(*value)), *key))
        .collect();
    ix.autocomplete(choices).await
}

/// Réponse éphémère, en tenant compte d'une réponse différée.
async fn say(ix: &Ix, text: impl Into<String>) -> Result<()> {
    let text = truncate(&text.into(), MESSAGE_LIMIT);
    if ix.answered() { ix.edit(Reply::text(text)).await } else { ix.reply(Reply::ephemeral(text)).await }
}

/// Droit de publier et appartenance au clan ; serveur de l'interaction.
async fn may_publish(ix: &Ix) -> Result<Option<Id<GuildMarker>>> {
    let Some(guild_id) = ix.guild_id() else {
        ix.reply(Reply::ephemeral(GUILD_ONLY)).await?;
        return Ok(None);
    };
    let allowed = permissions::require(ix, Perm::AnnoncesPublier).await?
        && permissions::require_member(ix, ix.user_id(), &ix.username()).await?;
    Ok(allowed.then_some(guild_id))
}

/// Vérifie les options (sans attendre le formulaire pour une erreur), puis ouvre le formulaire.
pub async fn open_modal(ix: &Ix, options: &Options) -> Result<()> {
    let Some(guild_id) = may_publish(ix).await? else { return Ok(()) };
    let Some(channel) = options.channel("salon").map(|id| id.to_string()) else {
        return say(ix, "Choisis le salon : `/annonces publier salon:#…`.").await;
    };
    let checked = parse_color(&options.string("couleur").unwrap_or_default()).and_then(|color| {
        let image = parse_image(&options.string("image").unwrap_or_default())?;
        let role = options.role("role").map(|id| id.to_string());
        let mention =
            Mention::parse(&options.string("mention").unwrap_or_default(), role.as_deref(), &guild_id.to_string())?;
        publish::check_channel(&ix.ctx, guild_id, &channel, &mention, ix.user_id())?;
        Ok((color, image, mention))
    });
    let (color, image, mention) = match checked {
        Ok(checked) => checked,
        Err(message) => return say(ix, message).await,
    };
    ix.modal(modal_id(&channel, color, &mention), "Publier une annonce".to_owned(), modal_fields(image.as_deref()))
        .await
}

fn modal_fields(image: Option<&str>) -> Vec<Component> {
    let mut title = text_input(TITLE_FIELD, TextInputStyle::Short);
    title.max_length = Some(TITLE_MAX as u16);
    let mut text = text_input(TEXT_FIELD, TextInputStyle::Paragraph);
    text.max_length = Some(TEXT_MAX as u16);
    text.placeholder = Some("Markdown Discord accepté : **gras**, listes, liens…".to_owned());
    let mut picture = text_input(IMAGE_FIELD, TextInputStyle::Short);
    picture.required = Some(false);
    picture.max_length = Some(IMAGE_MAX as u16);
    picture.value = image.map(str::to_owned);
    picture.placeholder = Some("https://… (facultatif)".to_owned());
    vec![
        label("Titre", None, Component::TextInput(title)),
        label("Texte", None, Component::TextInput(text)),
        label("Image", Some("Adresse https d'une image, affichée sous le texte"), Component::TextInput(picture)),
    ]
}

/// Formulaire envoyé : tout est revalidé (le `custom_id` vient du client), puis publié.
pub async fn submit(
    ix: &Ix,
    custom_id: &CustomId<'_>,
    data: &twilight_model::application::interaction::modal::ModalInteractionData,
) -> Result<()> {
    let Some(guild_id) = may_publish(ix).await? else { return Ok(()) };
    let Some((channel, color, mention)) = parse_modal_id(custom_id.id, custom_id.payload) else {
        return say(ix, "Formulaire périmé : relance `/annonces publier`.").await;
    };
    let title = modal_text(data, TITLE_FIELD);
    let text = modal_text(data, TEXT_FIELD);
    let draft = match Draft::parse(&title, &text, &super::color_hex(color), &modal_text(data, IMAGE_FIELD), mention) {
        Ok(draft) => draft,
        Err(message) => return keep_text(ix, &message, &title, &text).await,
    };
    ix.defer(true).await?;
    let saved = match publish::publish(&ix.ctx, guild_id, &channel, &draft, ix.user_id()).await {
        Ok(Ok(saved)) => saved,
        Ok(Err(message)) => return keep_text(ix, &message, &draft.title, &draft.text).await,
        Err(error) => {
            tracing::warn!(guild = %guild_id, %channel, ?error, "annonce du staff : publication impossible");
            let message = "Discord ne répond pas : réessaie dans quelques minutes.";
            return keep_text(ix, message, &draft.title, &draft.text).await;
        }
    };
    audit::record(ix, Entry::new(Action::AnnoncePubliee, None, draft.journal(&channel))).await;
    say(ix, format!("📣 Annonce publiée dans <#{channel}> ({}) : {}", draft.mention.label(), saved.message_url())).await
}

/// Refus après le formulaire : l'erreur, et le texte saisi pour ne pas le perdre.
async fn keep_text(ix: &Ix, message: &str, title: &str, text: &str) -> Result<()> {
    // Discord refuse un titre ou une description vide.
    let title = if title.trim().is_empty() { "Sans titre".to_owned() } else { truncate(title.trim(), TITLE_MAX) };
    let text = fit_bytes(&truncate(text.trim(), TEXT_MAX), EMBED_BYTES - title.len());
    let text = if text.is_empty() { "…".to_owned() } else { text };
    let mut reply = Reply::embed(EmbedBuilder::new().title(title).description(text).build()).hidden();
    reply.message.content = Some(format!("{message}\nTon texte, pour le recopier :"));
    if ix.answered() { ix.edit(reply).await } else { ix.reply(reply).await }
}

/// Coupe un texte à `budget` octets (« … » compris), sans casser un caractère.
fn fit_bytes(text: &str, budget: usize) -> String {
    if text.len() <= budget {
        return text.to_owned();
    }
    let mut out = String::new();
    for ch in text.chars() {
        if out.len() + ch.len_utf8() + '…'.len_utf8() > budget {
            break;
        }
        out.push(ch);
    }
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_text_is_cut_to_fit_the_embed() {
        assert_eq!(fit_bytes("court", 10), "court");
        let cut = fit_bytes(&"🛡".repeat(TEXT_MAX), 5000);
        assert!(cut.len() <= 5000 && cut.ends_with('…'), "{}", cut.len());
        assert_eq!(fit_bytes("ééé", 5), "é…");
    }
}
