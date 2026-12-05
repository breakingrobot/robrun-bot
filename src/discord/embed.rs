//! Petits utilitaires autour d'`EmbedBuilder`.

use twilight_model::channel::message::embed::EmbedFooter;
use twilight_util::builder::embed::EmbedFooterBuilder;

pub use twilight_util::builder::embed::EmbedBuilder;

pub fn footer(text: impl Into<String>) -> EmbedFooter {
    EmbedFooterBuilder::new(text).build()
}
