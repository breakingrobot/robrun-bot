//! Boutons, menus et formulaires des ops : « Nouvelle op » en trois clics
//! (bouton, type, formulaire pré-rempli), réponses, clôture, annulation et
//! absences.

use super::{
    Kind, Outcome, Status,
    actions::{NOTE_MAX, OpForm, REASON_MAX, TITLE_MAX},
    commands, next_combat,
    service::paris_day,
    views::{self, cid},
};
use crate::{
    discord::{
        commands::{modal_select, modal_text},
        components::{self, ButtonExt as _, label, row, select_option, string_select, text_input},
        interaction::{Ix, Reply},
    },
    modules::{
        cycle::{panel::server_label, service as cycles},
        permissions::{self, Perm},
    },
    util::{ids::CustomId, time::DbTime},
};
use anyhow::Result;
use twilight_model::{
    application::interaction::{message_component::MessageComponentInteractionData, modal::ModalInteractionData},
    channel::message::{
        Component,
        component::{ButtonStyle, TextInputStyle},
    },
};

/// Champ texte d'une ligne, avec une valeur de départ.
fn field(id: &str, placeholder: &str, value: Option<String>, max: u16, required: bool) -> Component {
    let mut input = text_input(id, TextInputStyle::Short);
    input.placeholder = Some(placeholder.to_owned());
    input.value = value.filter(|v| !v.is_empty());
    input.max_length = Some(max);
    input.required = Some(required);
    Component::TextInput(input)
}

fn paris(at: DbTime, format: &str) -> String {
    at.paris().strftime(format).to_string()
}

pub async fn component(ix: &Ix, custom_id: &CustomId<'_>, data: &MessageComponentInteractionData) -> Result<()> {
    match custom_id.action {
        "new" => {
            if !permissions::require(ix, Perm::OpCreer).await? {
                return Ok(());
            }
            ix.reply(Reply::ephemeral("Quel type d'op ?").with_components(views::kind_menu())).await
        }
        "kind" => match data.values.first().and_then(|code| Kind::from_code(code)) {
            Some(kind) => create_modal(ix, kind).await,
            None => Ok(()),
        },
        "rsvp" => match custom_id.payload.and_then(Status::from_code) {
            Some(status) => commands::respond(ix, custom_id.id, status).await,
            None => Ok(()),
        },
        "close" => {
            if !permissions::require(ix, Perm::OpCreer).await? {
                return Ok(());
            }
            close_modal(ix, custom_id.id).await
        }
        "cancel" => {
            if !permissions::require(ix, Perm::OpCreer).await? {
                return Ok(());
            }
            let confirm = components::button(cid("cancel-yes", custom_id.id), "Annuler l'op", ButtonStyle::Danger)
                .with_emoji("🚫");
            ix.reply(
                Reply::ephemeral("Annuler cette op ? Ses réponses restent, son vocal disparaît.")
                    .with_components(vec![row(vec![Component::Button(confirm)])]),
            )
            .await
        }
        "cancel-yes" => commands::close(ix, custom_id.id, Outcome::Annulee, None).await,
        "absences" => commands::show_absences(ix).await,
        "absence-new" => {
            if !permissions::require(ix, Perm::OpRepondre).await? {
                return Ok(());
            }
            absence_modal(ix).await
        }
        "absence-del" => match data.values.first() {
            Some(id) => commands::remove_absence(ix, id).await,
            None => Ok(()),
        },
        _ => Ok(()),
    }
}

/// Formulaire de création, pré-rempli : titre, date, heure (prochain combat
/// pour un conflit), effectif, et serveur de jeu s'il y en a plusieurs.
async fn create_modal(ix: &Ix, kind: Kind) -> Result<()> {
    create_modal_titled(ix, kind, None).await
}

/// Même formulaire, titre pré-rempli (« Lancer en op » depuis l'encyclopédie).
pub async fn create_modal_titled(ix: &Ix, kind: Kind, title: Option<&str>) -> Result<()> {
    if !permissions::require(ix, Perm::OpCreer).await? {
        return Ok(());
    }
    let now = DbTime::now();
    let (date, time) = if kind.is_conflict() {
        let combat = next_combat(kind, now);
        (paris(combat, "%d/%m/%Y"), Some(paris(combat, "%H:%M")))
    } else {
        (paris(now, "%d/%m/%Y"), None)
    };
    let (time_label, size_help) = match kind {
        Kind::Commerce => ("Heure du combat", "3, 6 ou 12"),
        Kind::District => ("Heure du combat", "12"),
        _ => ("Heure de début", "Facultatif"),
    };
    let mut fields = vec![
        label(
            "Titre",
            Some("Facultatif"),
            field(
                "titre",
                kind.label(),
                Some(title.map_or_else(|| kind.label().to_owned(), |t| t.chars().take(TITLE_MAX).collect())),
                TITLE_MAX as u16,
                false,
            ),
        ),
        label("Date", Some("JJ/MM/AAAA"), field("date", "12/12/2026", Some(date), 10, true)),
        label(time_label, Some("HH:MM, heure de Paris"), field("heure", "21:00", time, 5, true)),
        label(
            "Effectif",
            Some(size_help),
            field("effectif", size_help, kind.default_size().map(|s| s.to_string()), 2, false),
        ),
    ];
    let guild = ix.guild_id().map(|id| id.to_string()).unwrap_or_default();
    let running = cycles::active(&ix.ctx.db, &guild).await?;
    if running.len() > 1 {
        let options = running
            .iter()
            .take(25)
            .map(|c| select_option(server_label(&c.server_id, c.server_name.as_deref()), c.id.clone()))
            .collect();
        fields.push(label(
            "Serveur de jeu",
            None,
            Component::SelectMenu(string_select("serveur".to_owned(), "Serveur de jeu de l'op", options)),
        ));
    }
    ix.modal(
        views::cid_with("create-modal", "panel", kind.code()),
        format!("{} {}", kind.emoji(), kind.label()),
        fields,
    )
    .await
}

async fn close_modal(ix: &Ix, op_id: &str) -> Result<()> {
    let outcomes = [Outcome::Reussie, Outcome::Echouee]
        .iter()
        .map(|o| {
            let mut option = select_option(o.label(), o.code());
            option.emoji = Some(components::emoji(o.emoji()));
            option
        })
        .collect();
    ix.modal(
        cid("close-modal", op_id),
        "Clore l'op".to_owned(),
        vec![
            label("Résultat", None, Component::SelectMenu(string_select("issue".to_owned(), "Résultat", outcomes))),
            label(
                "Précision",
                Some("Facultatif : butin, adversaire…"),
                field("note", "", None, NOTE_MAX as u16, false),
            ),
        ],
    )
    .await
}

async fn absence_modal(ix: &Ix) -> Result<()> {
    let today = paris_day(DbTime::now()).strftime("%d/%m/%Y").to_string();
    ix.modal(
        cid("absence-modal", "panel"),
        "Déclarer une absence".to_owned(),
        vec![
            label("Premier jour", Some("JJ/MM/AAAA"), field("du", "24/12/2026", Some(today), 10, true)),
            label("Dernier jour", Some("Vide : un seul jour"), field("au", "26/12/2026", None, 10, false)),
            label(
                "Motif",
                Some("Facultatif, visible des lieutenants"),
                field("motif", "", None, REASON_MAX as u16, false),
            ),
        ],
    )
    .await
}

pub async fn modal(ix: &Ix, custom_id: &CustomId<'_>, data: &ModalInteractionData) -> Result<()> {
    let text = |id: &str| Some(modal_text(data, id)).filter(|value| !value.trim().is_empty());
    match custom_id.action {
        "create-modal" => {
            let form = OpForm {
                kind: custom_id.payload.and_then(Kind::from_code),
                title: text("titre"),
                date: text("date"),
                time: modal_text(data, "heure"),
                size: match text("effectif").map(|raw| raw.trim().parse::<i64>()) {
                    Some(Ok(size)) => Some(size),
                    Some(Err(_)) => return ix.reply(Reply::ephemeral("L'effectif est un nombre de joueurs.")).await,
                    None => None,
                },
                cycle: modal_select(data, "serveur").into_iter().next(),
            };
            commands::create(ix, &form).await
        }
        "close-modal" => {
            let outcome = modal_select(data, "issue")
                .first()
                .and_then(|code| Outcome::from_code(code))
                .unwrap_or(Outcome::Reussie);
            commands::close(ix, custom_id.id, outcome, text("note").as_deref()).await
        }
        "absence-modal" => {
            commands::add_absence(ix, &modal_text(data, "du"), text("au").as_deref(), text("motif").as_deref()).await
        }
        _ => Ok(()),
    }
}
