//! Écran de guerre : vue plein écran du site pour un second moniteur pendant
//! une op (phase et compte à rebours, présents par trio, places manquantes,
//! alertes raid ouvertes, qui est en jeu).
//!
//! L'écran ne fait que lire : il assemble côté site les données des ops, de
//! l'alerte raid et de l'accueil, chacune sous son propre droit, et suit leurs
//! sujets en direct. Côté Discord, il s'ouvre depuis le message de chaque op
//! encore ouverte.

use crate::discord::{components::ButtonExt as _, site};
use twilight_model::{
    channel::message::{
        Component,
        component::{Button, ButtonStyle},
    },
    id::{Id, marker::GuildMarker},
};

pub const LABEL: &str = "Écran de guerre";
const EMOJI: &str = "🖥️";

/// Boutons liens sous le message d'une op : « Ouvrir sur le site », puis
/// « Écran de guerre » tant que l'op est ouverte. Rien sans site configuré.
pub fn op_links(base: Option<&str>, guild_id: Id<GuildMarker>, op_id: &str, open: bool) -> Vec<Component> {
    let Some(base) = base else {
        return Vec::new();
    };
    let mut links = vec![site::link_button(format!("{base}{}", site::path(guild_id, site::Page::Ops)), site::LABEL)];
    if open {
        let url = format!("{base}{}", site::path(guild_id, site::Page::Guerre { op: Some(op_id) }));
        links.push(Component::Button(
            Button {
                id: None,
                custom_id: None,
                disabled: false,
                emoji: None,
                label: Some(LABEL.to_owned()),
                style: ButtonStyle::Link,
                url: Some(url),
                sku_id: None,
            }
            .with_emoji(EMOJI),
        ));
    }
    links
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urls(links: &[Component]) -> Vec<(String, String)> {
        links
            .iter()
            .map(|link| {
                let Component::Button(button) = link else { panic!("bouton attendu") };
                assert_eq!((button.style, button.custom_id.as_deref()), (ButtonStyle::Link, None));
                (button.label.clone().unwrap_or_default(), button.url.clone().unwrap_or_default())
            })
            .collect()
    }

    #[test]
    fn an_open_op_links_to_the_site_and_to_its_war_screen() {
        let links = op_links(Some("https://bot.example"), Id::new(42), "op1", true);
        assert_eq!(
            urls(&links),
            [
                (site::LABEL.to_owned(), "https://bot.example/serveurs/42/ops".to_owned()),
                (LABEL.to_owned(), "https://bot.example/serveurs/42/guerre?op=op1".to_owned()),
            ]
        );
    }

    #[test]
    fn a_closed_op_keeps_only_the_site_link_and_no_site_means_no_link() {
        let links = op_links(Some("https://bot.example"), Id::new(42), "op1", false);
        assert_eq!(urls(&links), [(site::LABEL.to_owned(), "https://bot.example/serveurs/42/ops".to_owned())]);
        assert!(op_links(None, Id::new(42), "op1", true).is_empty());
    }
}
