//! Rendu des annonces, sans Discord ni base : message de chaque annonce
//! (Components V2), formulaire du résumé, journal.

use super::{SUMMARY_MAX, bbcode, service::Annonce};
use crate::{
    discord::components::{container, label, separator, text_display, text_displays, text_input},
    util::{
        format::{TEXT_DISPLAY_LIMIT, V2_TEXT_LIMIT, truncate},
        ids::encode_custom_id,
    },
};
use twilight_model::channel::message::{
    Component,
    component::{MediaGallery, MediaGalleryItem, TextInputStyle, UnfurledMediaItem},
};

pub const NAMESPACE: &str = "annonces";
/// Bleu Steam.
const COLOR: u32 = 0x1b_9f_ff;
/// Texte réservé au bouton « Ouvrir sur le site » et aux marges de sécurité.
const RESERVED: usize = 200;
/// Champ du résumé dans le formulaire.
pub const SUMMARY_FIELD: &str = "summary";

/// `custom_id` d'un composant des annonces.
pub fn cid(action: &str, id: &str) -> String {
    encode_custom_id(NAMESPACE, action, id, None)
}

/// En-tête : titre (lien vers Steam), auteur et date.
fn head(annonce: &Annonce) -> String {
    let title = truncate(&annonce.title.replace(['[', ']'], ""), 200);
    let title = format!("[{title}]({})", super::steam_url(&annonce.url));
    let mut by = format!("-# 📰 Annonce Steam · <t:{}:D>", annonce.published_at.unix());
    if !annonce.author.trim().is_empty() {
        by.push_str(&format!(" · {}", truncate(annonce.author.trim(), 60)));
    }
    format!("## {title}\n{by}")
}

/// Résumé d'un Lead, s'il y en a un.
fn summary_block(annonce: &Annonce) -> Option<String> {
    let summary = annonce.summary.as_deref()?;
    let by = annonce.summary_by.as_deref().map(|user| format!(" — <@{user}>")).unwrap_or_default();
    Some(format!("**📝 En bref**{by}\n{}", truncate(summary, SUMMARY_MAX)))
}

/// Corps converti, coupé au budget avec un lien vers la suite sur Steam.
fn body(markdown: &str, url: &str, budget: usize) -> String {
    if markdown.len() <= budget {
        return markdown.to_owned();
    }
    let more = format!("\n\n… [Lire la suite sur Steam]({})", super::steam_url(url));
    let budget = budget.saturating_sub(4);
    let mut cut = budget.saturating_sub(more.len());
    while !markdown.is_char_boundary(cut) {
        cut -= 1;
    }
    // Coupe à la dernière fin de ligne, pour ne pas casser une liste ou un lien.
    let kept = markdown[..cut].rfind('\n').map_or(&markdown[..cut], |end| &markdown[..end]);
    // Coupé au milieu d'un bloc de code : on le referme, sinon la suite s'afficherait en code.
    let fence = if kept.matches("```").count() % 2 == 1 { "\n```" } else { "" };
    format!("{}{fence}{more}", kept.trim_end())
}

/// Message d'une annonce : titre, résumé du Lead, patch note, illustration.
pub fn message(annonce: &Annonce) -> Vec<Component> {
    let converted = bbcode::to_markdown(&annonce.contents);
    let head = head(annonce);
    let summary = summary_block(annonce);
    let used = head.len() + summary.as_ref().map_or(0, String::len);
    let budget = V2_TEXT_LIMIT.saturating_sub(used + RESERVED);
    let mut inner = vec![text_display(truncate(&head, TEXT_DISPLAY_LIMIT))];
    if let Some(summary) = summary {
        inner.push(separator());
        inner.extend(text_displays(&summary));
    }
    let text = body(&converted.markdown, &annonce.url, budget);
    if !text.is_empty() {
        inner.push(separator());
        inner.extend(text_displays(&text));
    }
    if let Some(image) = converted.image {
        inner.push(Component::MediaGallery(MediaGallery {
            id: None,
            items: vec![MediaGalleryItem {
                media: UnfurledMediaItem { url: image, proxy_url: None, height: None, width: None, content_type: None },
                description: None,
                spoiler: None,
            }],
        }));
    }
    vec![container(Some(COLOR), inner)]
}

/// Formulaire du résumé, prérempli avec le résumé actuel.
pub fn summary_modal_field(current: Option<&str>) -> Component {
    let mut input = text_input(SUMMARY_FIELD, TextInputStyle::Paragraph);
    input.required = Some(false);
    input.max_length = Some(SUMMARY_MAX as u16);
    input.value = current.map(str::to_owned);
    input.placeholder = Some("Ce qui change pour le clan, en quelques lignes. Vide : retire le résumé.".to_owned());
    label("Résumé pour le clan", None, Component::TextInput(input))
}

/// Ligne de liste : « Patch 0.3.2 — <t:…:D> ».
pub fn list_line(annonce: &Annonce) -> String {
    let title = truncate(&annonce.title.replace(['[', ']'], ""), 100);
    let title = match annonce.message_url() {
        Some(link) => format!("[{title}]({link})"),
        None => format!("**{title}**"),
    };
    let summed = if annonce.summary.is_some() { " · 📝" } else { "" };
    format!("• {title} — <t:{}:D>{summed}", annonce.published_at.unix())
}

/// Détail du journal pour un résumé posé ou retiré.
pub fn journal_summary(annonce: &Annonce) -> String {
    match &annonce.summary {
        Some(summary) => format!("**{}** — {}", annonce.title, truncate(summary, 300)),
        None => format!("**{}** — résumé retiré", annonce.title),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        discord::components::{v2_text, v2_usage},
        util::time::utc,
    };

    fn annonce(contents: &str) -> Annonce {
        Annonce {
            id: "a1".into(),
            guild_id: "g1".into(),
            gid: "5123".into(),
            title: "Patch 0.3.2".into(),
            url: "https://store.steampowered.com/news/5123".into(),
            author: "Kefir".into(),
            contents: contents.into(),
            published_at: utc(2026, 12, 5, 18, 0, 0),
            channel_id: Some("10".into()),
            message_id: Some("99".into()),
            posted_at: None,
            summary: None,
            summary_by: None,
            summary_at: None,
            status: "PUBLIEE".into(),
        }
    }

    #[test]
    fn a_patch_note_is_titled_linked_and_illustrated() {
        let components = message(&annonce("[img]{STEAM_CLAN_IMAGE}/1/a.png[/img][h2]Fixes[/h2][list][*]Crash[/list]"));
        let text = v2_text(&components);
        assert!(text.contains("## [Patch 0.3.2](https://store.steampowered.com/news/5123)"), "{text}");
        assert!(text.contains("Kefir") && text.contains("## Fixes\n\n- Crash"), "{text}");
        assert!(!text.contains("En bref"));
        let Component::Container(inner) = &components[0] else { panic!("encadré attendu") };
        assert!(inner.components.iter().any(|c| matches!(c, Component::MediaGallery(_))));
    }

    #[test]
    fn a_long_patch_note_fits_discord_and_points_to_steam() {
        let long = (0..800).map(|i| format!("[*]Correction numéro {i}")).collect::<String>();
        let mut summed = annonce(&format!("[list]{long}[/list]"));
        summed.summary = Some("é".repeat(SUMMARY_MAX));
        summed.summary_by = Some("45".into());
        let components = message(&summed);
        let (text, count) = v2_usage(&components);
        assert!(text <= V2_TEXT_LIMIT, "{text} octets");
        assert!(count < 30, "{count} composants");
        let all = v2_text(&components);
        assert!(all.contains("**📝 En bref** — <@45>"), "{all}");
        assert!(all.ends_with("… [Lire la suite sur Steam](https://store.steampowered.com/news/5123)"), "{all}");
    }

    #[test]
    fn a_cut_inside_a_code_block_closes_it_before_the_link() {
        let code = (0..400).map(|i| format!("ligne {i}\n")).collect::<String>();
        let all = v2_text(&message(&annonce(&format!("[code]{code}[/code]"))));
        assert_eq!(all.matches("```").count() % 2, 0, "{all}");
        assert!(all.ends_with("```\n\n… [Lire la suite sur Steam](https://store.steampowered.com/news/5123)"), "{all}");
    }

    #[test]
    fn a_summary_of_emojis_still_fits_the_byte_budget() {
        let mut summed = annonce(&"[p]Texte assez long pour remplir.[/p]".repeat(200));
        summed.summary = Some("🛡".repeat(SUMMARY_MAX));
        summed.summary_by = Some("45".into());
        let (text, _) = v2_usage(&message(&summed));
        assert!(text <= V2_TEXT_LIMIT, "{text} octets");
    }

    #[test]
    fn list_lines_link_to_the_message_and_flag_a_summary() {
        let mut posted = annonce("x");
        assert_eq!(
            list_line(&posted),
            format!("• [Patch 0.3.2](https://discord.com/channels/g1/10/99) — <t:{}:D>", posted.published_at.unix())
        );
        posted.message_id = None;
        posted.summary = Some("Court".into());
        assert!(list_line(&posted).starts_with("• **Patch 0.3.2** — ") && list_line(&posted).ends_with(" · 📝"));
        assert_eq!(journal_summary(&posted), "**Patch 0.3.2** — Court");
    }
}
