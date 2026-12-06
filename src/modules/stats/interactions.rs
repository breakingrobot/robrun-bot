//! Boutons et formulaire du panneau des classements : bascule « Cycle / Tous
//! les temps » (éphémère), « Ma fiche », déclaration des années de prison.
//! Chaque clic revérifie le droit et, pour une écriture, la garde membre.

use super::{
    commands, parse_typed_years, service,
    views::{self, Click, YEARS_FIELD},
};
use crate::{
    discord::{
        commands::modal_text,
        components::{label, text_input},
        interaction::{Ix, Reply},
    },
    modules::{
        cycle::JAIL_YEARS_MAX,
        permissions::{self, Perm},
    },
    util::{ids::CustomId, time::DbTime},
};
use anyhow::Result;
use twilight_model::{
    application::interaction::modal::ModalInteractionData,
    channel::message::{Component, component::TextInputStyle},
};

pub async fn component(ix: &Ix, custom_id: &CustomId<'_>) -> Result<()> {
    match views::click(custom_id.action, custom_id.id) {
        Some(Click::Period { all_time, in_place }) => period(ix, all_time, in_place).await,
        Some(Click::Sheet) => commands::sheet(ix, ix.user_id()).await,
        Some(Click::Declare) => declare_modal(ix).await,
        _ => Ok(()),
    }
}

pub async fn modal(ix: &Ix, custom_id: &CustomId<'_>, data: &ModalInteractionData) -> Result<()> {
    let Some(Click::Declared { cycle }) = views::click(custom_id.action, custom_id.id) else {
        return Ok(());
    };
    let years = match parse_typed_years(&modal_text(data, YEARS_FIELD)) {
        Ok(years) => years,
        Err(message) => return ix.reply(Reply::ephemeral(message)).await,
    };
    // Mêmes règles que `/stats prison` : droit, garde membre, cycle du serveur
    // encore déclarable (revérifiés ici, le formulaire a pu rester ouvert), journal.
    commands::prison(ix, years, ix.user_id(), &ix.username(), Some(cycle)).await
}

/// Classements d'une période, en réponse éphémère (le panneau public reste
/// sur le cycle) ; depuis la vue éphémère, elle est remplacée.
async fn period(ix: &Ix, all_time: bool, in_place: bool) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else { return Ok(()) };
    if !permissions::require(ix, Perm::StatsVoir).await? {
        return Ok(());
    }
    let board = super::panel::board(&ix.ctx, guild_id, all_time, DbTime::now()).await?;
    let (text, components) = views::view(&board);
    let reply = Reply::ephemeral(text).with_components(components);
    if in_place { ix.update(reply).await } else { ix.reply(reply).await }
}

/// Formulaire des années de prison, ouvert seulement à qui peut déclarer pour
/// lui-même ; prérempli avec sa déclaration s'il n'y a qu'un cycle à déclarer.
async fn declare_modal(ix: &Ix) -> Result<()> {
    let Some(guild_id) = ix.guild_id() else { return Ok(()) };
    if !permissions::require(ix, Perm::StatsDeclarer).await?
        || !permissions::require_member(ix, ix.user_id(), &ix.username()).await?
    {
        return Ok(());
    }
    let (db, guild) = (&ix.ctx.db, guild_id.to_string());
    let declarable = service::declarable(db, &guild, DbTime::now()).await?;
    let (cycle, title, current) = match declarable.as_slice() {
        [] => return ix.reply(Reply::ephemeral(service::NO_DECLARABLE)).await,
        [only] => (
            only.id.clone(),
            format!("Années de prison · {}", service::period_label(Some(only))),
            service::declared(db, &guild, &only.id, &ix.user_id().to_string()).await?,
        ),
        _ => {
            let several = "Plusieurs cycles sont ouverts à la déclaration : utilise `/stats prison annees: cycle:`.";
            return ix.reply(Reply::ephemeral(several)).await;
        }
    };
    let mut input = text_input(YEARS_FIELD, TextInputStyle::Short);
    input.min_length = Some(1);
    input.max_length = Some(2);
    input.placeholder = Some(format!("0 à {JAIL_YEARS_MAX}"));
    input.value = current.map(|years| years.to_string());
    let field = label(
        &format!("Années de prison (0 à {JAIL_YEARS_MAX})"),
        Some("0 efface ta déclaration"),
        Component::TextInput(input),
    );
    ix.modal(views::declare_modal_id(&cycle), title, vec![field]).await
}
