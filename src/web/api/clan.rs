//! Règles communes aux pages du lot 1 : qui fait partie du clan, qui est du
//! staff, ce que chacun voit d'un compte Steam masqué.

use super::{ApiError, ApiResult, Session};
use crate::{
    context::Ctx,
    modules::{
        audit::{self, Entry},
        permissions::Perm,
        steam::service::Link,
    },
};
use twilight_model::id::{Id, marker::GuildMarker};

/// Les données du clan (serveur de jeu, équipes, qui est en jeu) ne sont
/// visibles qu'à partir du rang Soldat (rôle membre), ou à « Gérer le serveur ».
pub fn require_clan(session: &Session, raw: &str) -> ApiResult<Id<GuildMarker>> {
    let guild_id = session.member_of(raw)?;
    match session.access.guild(guild_id) {
        Some(guild) if guild.in_group() || guild.is_admin() => Ok(guild_id),
        _ => Err(ApiError::forbidden("Réservé aux membres du clan (rang Soldat et plus).")),
    }
}

/// Rien n'est enregistré au nom de quelqu'un hors du clan : la personne
/// connectée doit avoir un rang (Soldat, Lieutenant ou Lead).
pub fn require_rank(session: &Session, guild_id: Id<GuildMarker>) -> ApiResult<()> {
    if session.access.guild(guild_id).is_some_and(|g| g.in_group()) {
        Ok(())
    } else {
        Err(ApiError::invalid("Tu n'as pas le rôle membre du clan : rien n'est enregistré à ton nom."))
    }
}

/// Journalise une écriture faite depuis le site par la personne connectée.
pub async fn record(ctx: &Ctx, session: &Session, guild_id: Id<GuildMarker>, entry: Entry) {
    let actor = session.actor_name(ctx, guild_id);
    audit::record_web(ctx, guild_id, session.viewer.id, &actor, entry).await;
}

/// Ce que la personne connectée voit des comptes Steam : le sien, ceux qui ne
/// sont pas masqués, et tous pour le staff (`membre.fiche`, Lieutenants par défaut).
#[derive(Clone, Debug)]
pub struct Sight {
    pub me: String,
    pub staff: bool,
}

impl Sight {
    pub fn of(session: &Session, guild_id: Id<GuildMarker>) -> Self {
        Self { me: session.viewer.id.to_string(), staff: session.can(guild_id, Perm::MembreFiche) }
    }

    pub fn sees(&self, link: &Link) -> bool {
        !link.hidden || self.staff || link.user_id == self.me
    }

    /// Savoir si un membre est lié ou non : lui-même et le staff.
    pub fn knows_link_of(&self, user_id: &str) -> bool {
        self.staff || user_id == self.me
    }
}
