//! Panneau « Lier ton compte Steam » : message permanent avec les boutons
//! Lier mon compte, Mon profil, Masquer / montrer.

use super::{interactions::NAMESPACE, store};
use crate::{
    context::Ctx,
    discord::{
        components::{self, ButtonExt as _, container, separator, text_display},
        messages::{self, Outgoing, parse_id},
    },
    util::ids::encode_custom_id,
};
use anyhow::Result;
use twilight_model::channel::message::{Component, component::ButtonStyle};

fn button(action: &str, label: &str, emoji: &str, style: ButtonStyle) -> Component {
    Component::Button(
        components::button(encode_custom_id(NAMESPACE, action, "panel", None), label, style).with_emoji(emoji),
    )
}

/// Rendu du panneau : texte fixe et boutons.
pub fn render() -> Vec<Component> {
    let text = "## 🔗 Lie ton compte Steam\n\
                Lier ton compte te fait apparaître dans « Qui est en jeu » et t'ouvre les équipes et les vocaux \
                à la demande. La connexion se fait avec Steam sur le site du clan : le bot ne voit jamais ton mot \
                de passe.\n\n\
                -# Une fois lié, ton temps de jeu sur ROB RUN est suivi par le bot (profil Steam public requis). \
                Tu peux masquer ton compte aux autres membres ; le staff le voit toujours.";
    vec![container(
        Some(0x1b2838),
        vec![
            text_display(text),
            separator(),
            components::row(vec![
                button("link", "Lier mon compte", "🔗", ButtonStyle::Primary),
                button("profile", "Mon profil", "👤", ButtonStyle::Secondary),
                button("visibility", "Masquer / montrer", "🙈", ButtonStyle::Secondary),
            ]),
        ],
    )]
}

/// Publie (ou met à jour) le panneau dans le salon configuré.
pub async fn publish(ctx: &Ctx, guild: &str) -> Result<()> {
    let mut config = store::config(&ctx.db, guild).await?;
    let Some(channel_id) = config.link_channel_id.as_deref().and_then(parse_id) else {
        return Ok(());
    };
    let known = config.link_message_id.as_deref().and_then(parse_id);
    if let Some(message_id) = messages::upsert(ctx, channel_id, known, &Outgoing::components_v2(render())).await? {
        config.link_message_id = Some(message_id.to_string());
        store::save_config(&ctx.db, guild, &config).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discord::components::{v2_text, v2_usage};
    use crate::util::format::{V2_COMPONENT_LIMIT, V2_TEXT_LIMIT};

    #[test]
    fn the_link_panel_offers_its_three_buttons() {
        let components = render();
        let (bytes, count) = v2_usage(&components);
        assert!(bytes <= V2_TEXT_LIMIT && count <= V2_COMPONENT_LIMIT);
        assert!(v2_text(&components).contains("temps de jeu sur ROB RUN est suivi"));
        let Component::Container(inner) = &components[0] else { panic!("encadré") };
        let Some(Component::ActionRow(row)) = inner.components.last() else { panic!("boutons") };
        let ids: Vec<&str> = row
            .components
            .iter()
            .filter_map(|c| match c {
                Component::Button(b) => b.custom_id.as_deref(),
                _ => None,
            })
            .collect();
        assert_eq!(ids, ["steam:link:panel", "steam:profile:panel", "steam:visibility:panel"]);
    }
}
