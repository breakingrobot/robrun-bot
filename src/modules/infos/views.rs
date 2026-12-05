//! Rendu des panneaux d'information, sans Discord ni base : embed et boutons
//! de chaque panneau (bornés aux limites des embeds), formulaire de
//! modification, réponses de « J'accepte », détail du journal.

use super::{BODY_MAX, FOOTER_MAX, IMAGE_MAX, Kind, TITLE_MAX, Texts, service::Accepted};
use crate::{
    discord::{
        components::{self, ButtonExt as _, label, row, select_option, string_select, text_input},
        embed::{EmbedBuilder, footer},
    },
    util::{format::truncate, ids::encode_custom_id},
};
use twilight_model::channel::message::{
    Component, Embed,
    component::{Button, ButtonStyle, TextInputStyle},
};
use twilight_util::builder::embed::ImageSource;

pub const NAMESPACE: &str = "infos";
/// Titre et texte du recrutement fermé (le titre saisi vaut pour le recrutement ouvert).
pub const CLOSED_TITLE: &str = "🔒 Recrutement fermé";
const CLOSED_BODY: &str = "Le clan ne recrute pas pour le moment. Repasse plus tard : ce message change dès la \
                           réouverture.";
/// Limites des embeds, en unités UTF-16 (comptées comme Discord).
const EMBED_TITLE: usize = 256;
const EMBED_DESCRIPTION: usize = 4096;
const EMBED_FOOTER: usize = 2048;
const EMBED_TOTAL: usize = 6000;

/// `custom_id` d'un composant des panneaux d'information.
pub fn cid(action: &str, kind: Kind) -> String {
    encode_custom_id(NAMESPACE, action, kind.code(), None)
}

fn color(kind: Kind) -> u32 {
    match kind {
        Kind::Reglement => 0x58_65_f2,
        Kind::Aide => 0x2e_cc_71,
        Kind::Recrutement => 0xf2_b1_34,
    }
}

/// Lien vers le profil du bot : un clic ouvre la conversation privée.
pub fn dm_url(application_id: u64) -> String {
    format!("https://discord.com/users/{application_id}")
}

fn link(url: String, text: &str, emoji: &str) -> Component {
    Component::Button(
        Button {
            id: None,
            custom_id: None,
            disabled: false,
            emoji: None,
            label: Some(text.to_owned()),
            style: ButtonStyle::Link,
            url: Some(url),
            sku_id: None,
        }
        .with_emoji(emoji),
    )
}

/// Titre, texte et pied effectifs d'un panneau (texte par défaut si vide).
fn shown(kind: Kind, texts: &Texts) -> (String, String, Option<String>) {
    if kind == Kind::Recrutement && !texts.open {
        return (CLOSED_TITLE.to_owned(), CLOSED_BODY.to_owned(), None);
    }
    let title = texts.title.clone().unwrap_or_else(|| kind.default_title().to_owned());
    let body = texts.body.clone().unwrap_or_else(|| kind.default_body().to_owned());
    let footer = texts.footer.clone().or_else(|| kind.default_footer().map(str::to_owned));
    (title, body, footer)
}

/// Tronque à `units` unités UTF-16 (limites de Discord) et `bytes` octets
/// (twilight valide le total d'un embed en octets avant l'envoi), « … » compris.
fn fit(text: &str, units: usize, bytes: usize) -> String {
    if crate::util::format::len16(text) <= units && text.len() <= bytes {
        return text.to_owned();
    }
    let (mut out, mut used16) = (String::new(), 0);
    for ch in text.chars() {
        if used16 + ch.len_utf16() + 1 > units || out.len() + ch.len_utf8() + '…'.len_utf8() > bytes {
            break;
        }
        used16 += ch.len_utf16();
        out.push(ch);
    }
    out.push('…');
    out
}

/// Embed et boutons d'un panneau, bornés aux limites des embeds : un texte trop
/// long est tronqué, jamais refusé par Discord.
pub fn panel(kind: Kind, texts: &Texts, application_id: u64) -> (Embed, Vec<Component>) {
    let (title, body, foot) = shown(kind, texts);
    let title = fit(&title, EMBED_TITLE, EMBED_TITLE * 4);
    let foot = foot.map(|text| fit(&text, EMBED_FOOTER, EMBED_FOOTER));
    // Le titre compte aussi, par prudence, dans le total de 6000.
    let used = title.len() + foot.as_ref().map_or(0, String::len);
    let body = fit(&body, EMBED_DESCRIPTION, EMBED_TOTAL - used);
    let mut embed = EmbedBuilder::new().title(title).description(body).color(color(kind));
    if let Some(image) = texts.image_url.as_deref().and_then(|url| ImageSource::url(url).ok()) {
        embed = embed.image(image);
    }
    if let Some(text) = foot {
        embed = embed.footer(footer(text));
    }
    let buttons = match kind {
        Kind::Reglement => vec![Component::Button(
            components::button(cid("accept", kind), "J'accepte", ButtonStyle::Success).with_emoji("✅"),
        )],
        Kind::Aide => vec![link(dm_url(application_id), "Ouvrir un ticket", "🎫")],
        Kind::Recrutement if texts.open => vec![link(dm_url(application_id), "Candidater (MP au bot)", "📝")],
        Kind::Recrutement => Vec::new(),
    };
    let components = if buttons.is_empty() { Vec::new() } else { vec![row(buttons)] };
    (embed.build(), components)
}

/// Champ texte prérempli, facultatif (vide : texte par défaut).
fn field(id: &str, style: TextInputStyle, value: &str, max: usize) -> Component {
    let mut input = text_input(id, style);
    input.max_length = Some(max as u16);
    input.required = Some(false);
    input.value = (!value.is_empty()).then(|| truncate(value, max));
    Component::TextInput(input)
}

/// Formulaire de modification d'un panneau : `custom_id`, titre, champs.
/// Préremplis avec les textes actuels, ou ceux par défaut.
pub fn edit_modal(kind: Kind, texts: &Texts) -> (String, String, Vec<Component>) {
    let title = texts.title.clone().unwrap_or_else(|| kind.default_title().to_owned());
    let body = texts.body.clone().unwrap_or_else(|| kind.default_body().to_owned());
    let mut fields = vec![
        label("Titre", None, field("titre", TextInputStyle::Short, &title, TITLE_MAX)),
        label(
            "Texte",
            Some("Markdown Discord ; vide : texte par défaut"),
            field("texte", TextInputStyle::Paragraph, &body, BODY_MAX),
        ),
        label(
            "Image",
            Some("Facultatif : lien https vers une image"),
            field("image", TextInputStyle::Short, texts.image_url.as_deref().unwrap_or_default(), IMAGE_MAX),
        ),
    ];
    match kind {
        Kind::Reglement => {
            let foot = texts.footer.clone().unwrap_or_else(|| super::DEFAULT_FOOTER.to_owned());
            fields.push(label("Pied de page", None, field("pied", TextInputStyle::Short, &foot, FOOTER_MAX)));
        }
        Kind::Recrutement => {
            let option = |text: &str, value: &str, default: bool| {
                let mut option = select_option(text, value);
                option.default = default;
                option
            };
            let options = vec![
                option("Ouvert : le bouton « Candidater » s'affiche", "ouvert", texts.open),
                option("Fermé : le panneau dit que le clan ne recrute pas", "ferme", !texts.open),
            ];
            fields.push(label("État", None, Component::SelectMenu(string_select("etat".to_owned(), "État", options))));
        }
        Kind::Aide => {}
    }
    (cid("edit", kind), format!("Modifier : {}", kind.label()), fields)
}

/// Rôle d'acceptation au clic sur « J'accepte ».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleOutcome<'a> {
    /// Aucun rôle réglé.
    NotSet,
    /// Posé, ou déjà détenu.
    Given(&'a str),
    /// Discord a refusé (rôle du bot trop bas, « Gérer les rôles » manquant).
    Refused(&'a str),
    /// Rôle devenu dangereux : pas posé.
    Unsafe,
}

/// Réponse éphémère à « J'accepte » (aucune mention ne pingue : réponse éphémère).
/// `accepted` : `None` hors du clan (rien n'est noté, la réponse ne le prétend pas).
pub fn accept_text(accepted: Option<Accepted>, role: RoleOutcome<'_>) -> String {
    let base = match accepted {
        None => "✅ Merci d'avoir lu le règlement.".to_owned(),
        Some(Accepted::New) => "✅ Merci, ton acceptation du règlement est notée.".to_owned(),
        Some(Accepted::Already(at)) => format!("✅ Tu as déjà accepté le règlement le <t:{}:D>.", at.unix()),
    };
    match role {
        RoleOutcome::NotSet => base,
        RoleOutcome::Given(role) => format!("{base} Tu as maintenant le rôle <@&{role}>."),
        RoleOutcome::Refused(role) => format!(
            "{base}\n⚠️ Impossible de te donner le rôle <@&{role}> : le rôle du bot doit être placé au-dessus de lui \
             (Paramètres du serveur → Rôles) et avoir « Gérer les rôles ». Préviens un admin."
        ),
        RoleOutcome::Unsafe => {
            format!("{base}\n⚠️ Le rôle d'acceptation n'est plus sûr : préviens un admin (/config infos).")
        }
    }
}

/// Détail du journal pour une modification des textes.
pub fn journal(kind: Kind, texts: &Texts) -> String {
    let state = match kind {
        Kind::Recrutement if texts.open => " ouvert",
        Kind::Recrutement => " fermé",
        _ => "",
    };
    let title =
        texts.title.as_ref().map_or("titre par défaut".to_owned(), |t| format!("titre « {} »", truncate(t, 80)));
    let body = texts
        .body
        .as_ref()
        .map_or("texte par défaut".to_owned(), |b| format!("texte de {} caractères", b.chars().count()));
    let image = if texts.image_url.is_some() { "avec image" } else { "sans image" };
    let mut text = format!("**{}**{state} — {title}, {body}, {image}", kind.label());
    if kind == Kind::Reglement {
        text.push_str(if texts.footer.is_some() { ", pied modifié" } else { ", pied par défaut" });
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::infos::{BODY_MAX, FOOTER_MAX, IMAGE_MAX, TITLE_MAX};
    use twilight_model::channel::message::component::ButtonStyle;

    const APP: u64 = 4242;

    /// Libellé, style, `custom_id` et adresse de chaque bouton.
    fn buttons(components: &[Component]) -> Vec<(String, ButtonStyle, Option<String>, Option<String>)> {
        components
            .iter()
            .flat_map(|row| match row {
                Component::ActionRow(row) => row.components.clone(),
                _ => Vec::new(),
            })
            .filter_map(|c| match c {
                Component::Button(b) => Some((b.label.unwrap_or_default(), b.style, b.custom_id, b.url)),
                _ => None,
            })
            .collect()
    }

    fn valid(embed: &Embed, components: &[Component]) {
        twilight_validate::embed::embed(embed).unwrap_or_else(|error| panic!("embed refusé : {error}"));
        for component in components {
            twilight_validate::component::component_v1(component).unwrap_or_else(|e| panic!("composant : {e}"));
        }
    }

    #[test]
    fn the_rules_carry_their_texts_image_footer_and_the_accept_button() {
        let texts = Texts {
            title: Some("Règles".into()),
            body: Some("Respect.".into()),
            image_url: Some("https://cdn.example.org/a.png".into()),
            footer: None,
            open: true,
        };
        let (embed, components) = panel(Kind::Reglement, &texts, APP);
        valid(&embed, &components);
        assert_eq!((embed.title.as_deref(), embed.description.as_deref()), (Some("Règles"), Some("Respect.")));
        assert_eq!(embed.image.map(|i| i.url).as_deref(), Some("https://cdn.example.org/a.png"));
        assert_eq!(embed.footer.map(|f| f.text).as_deref(), Some(super::super::DEFAULT_FOOTER));
        assert_eq!(
            buttons(&components),
            [("J'accepte".to_owned(), ButtonStyle::Success, Some("infos:accept:reglement".to_owned()), None)]
        );
    }

    #[test]
    fn help_and_recruitment_point_to_a_private_message_to_the_bot() {
        let dm = Some(format!("https://discord.com/users/{APP}"));
        let (embed, components) = panel(Kind::Aide, &Texts::default(), APP);
        valid(&embed, &components);
        assert_eq!(embed.title.as_deref(), Some("🎫 Besoin d'aide ?"));
        assert!(embed.footer.is_none());
        assert_eq!(buttons(&components), [("Ouvrir un ticket".to_owned(), ButtonStyle::Link, None, dm.clone())]);

        let (embed, components) = panel(Kind::Recrutement, &Texts::default(), APP);
        assert_eq!(embed.title.as_deref(), Some("📝 Le clan recrute !"));
        assert!(embed.description.unwrap_or_default().contains("temps de jeu"));
        assert_eq!(buttons(&components), [("Candidater (MP au bot)".to_owned(), ButtonStyle::Link, None, dm)]);
    }

    #[test]
    fn a_closed_recruitment_says_so_without_the_apply_button() {
        let closed = Texts { title: Some("On recrute".into()), open: false, ..Texts::default() };
        let (embed, components) = panel(Kind::Recrutement, &closed, APP);
        valid(&embed, &components);
        assert_eq!(embed.title.as_deref(), Some(CLOSED_TITLE));
        assert!(embed.description.unwrap_or_default().contains("ne recrute pas"));
        assert!(components.is_empty());
    }

    #[test]
    fn the_longest_texts_still_fit_in_an_embed() {
        // Émojis : deux unités UTF-16 chacun, comme Discord les compte.
        let texts = Texts {
            title: Some("🎉".repeat(TITLE_MAX)),
            body: Some("🎉".repeat(BODY_MAX)),
            image_url: Some(format!("https://x.org/{}", "a".repeat(IMAGE_MAX - 14))),
            footer: Some("🎉".repeat(FOOTER_MAX)),
            open: true,
        };
        for kind in Kind::ALL {
            let (embed, components) = panel(kind, &texts, APP);
            valid(&embed, &components);
            assert!(twilight_validate::embed::chars(&embed) <= 6000);
            assert!(embed.description.unwrap_or_default().ends_with('…'), "texte tronqué, pas refusé");
        }
    }

    #[test]
    fn the_edit_form_is_prefilled_and_valid() {
        let texts = Texts { body: Some("Respect.".into()), ..Texts::default() };
        let (custom_id, title, fields) = edit_modal(Kind::Reglement, &texts);
        assert_eq!(custom_id, "infos:edit:reglement");
        assert!(title.chars().count() <= 45, "{title}");
        assert_eq!(fields.len(), 4, "titre, texte, image, pied");
        for field in &fields {
            twilight_validate::component::component_v2(field).unwrap_or_else(|e| panic!("champ : {e}"));
        }
        let values = text_values(&fields);
        assert_eq!(values["texte"], "Respect.");
        assert_eq!(values["titre"], Kind::Reglement.default_title(), "défaut proposé, à modifier");
        // Recrutement : un menu ouvert / fermé à la place du pied de page.
        let (_, _, fields) = edit_modal(Kind::Recrutement, &Texts { open: false, ..Texts::default() });
        assert_eq!(fields.len(), 4);
        assert!(!text_values(&fields).contains_key("pied"));
    }

    fn text_values(fields: &[Component]) -> std::collections::HashMap<String, String> {
        fields
            .iter()
            .filter_map(|field| match field {
                Component::Label(label) => match label.component.as_ref() {
                    Component::TextInput(input) => Some((input.custom_id.clone(), input.value.clone()?)),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    #[test]
    fn accepting_says_what_happened() {
        let at = crate::util::time::utc(2026, 12, 2, 18, 0, 0);
        let given = accept_text(Some(Accepted::New), RoleOutcome::Given("500"));
        assert!(given.contains("Tu as maintenant le rôle <@&500>."), "{given}");
        assert_eq!(
            accept_text(Some(Accepted::New), RoleOutcome::NotSet),
            "✅ Merci, ton acceptation du règlement est notée."
        );
        let again = accept_text(Some(Accepted::Already(at)), RoleOutcome::NotSet);
        assert!(again.contains(&format!("<t:{}:D>", at.unix())), "{again}");
        let refused = accept_text(Some(Accepted::New), RoleOutcome::Refused("500"));
        assert!(refused.contains("au-dessus") && refused.contains("notée"), "{refused}");
        let unsafe_role = accept_text(Some(Accepted::New), RoleOutcome::Unsafe);
        assert!(unsafe_role.contains("Le rôle d'acceptation n'est plus sûr : préviens un admin (/config infos)."));
    }

    #[test]
    fn someone_outside_the_clan_is_thanked_without_being_told_it_is_noted() {
        assert_eq!(accept_text(None, RoleOutcome::NotSet), "✅ Merci d'avoir lu le règlement.");
        assert_eq!(
            accept_text(None, RoleOutcome::Given("500")),
            "✅ Merci d'avoir lu le règlement. Tu as maintenant le rôle <@&500>."
        );
        for outcome in [RoleOutcome::NotSet, RoleOutcome::Refused("500"), RoleOutcome::Unsafe] {
            assert!(!accept_text(None, outcome).contains("noté"));
        }
    }

    #[test]
    fn the_journal_sums_up_the_change() {
        let texts = Texts { title: Some("Règles".into()), body: Some("x".repeat(120)), ..Texts::default() };
        assert_eq!(
            journal(Kind::Reglement, &texts),
            "**Règlement** — titre « Règles », texte de 120 caractères, sans image, pied par défaut"
        );
        assert_eq!(
            journal(Kind::Recrutement, &Texts { open: false, ..Texts::default() }),
            "**Recrutement** fermé — titre par défaut, texte par défaut, sans image"
        );
    }
}
