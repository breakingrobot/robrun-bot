//! Panneaux Discord qui dépendent des cycles et des équipes.
//!
//! Le panneau du cycle compte les trios complets, celui des équipes suit les
//! cycles en cours, « Qui est en jeu » regroupe les membres par équipe, celui
//! de l'alerte raid liste les bases des équipes : un changement de cycle ou
//! d'équipe les touche tous, qu'il vienne de Discord ou du site.

use crate::context::{Context, Ctx};
use crate::modules::equipes::{salons, service::Team};

/// Après un changement de cycle ou d'équipe : les panneaux, et le site en
/// direct. Chaque panneau trace ses erreurs ; rien n'est remonté, l'action qui
/// a précédé a déjà eu lieu.
pub async fn clan_changed(ctx: &Ctx, guild: &str) {
    crate::modules::cycle::panel::refresh(ctx, guild).await;
    crate::modules::equipes::panel::refresh(ctx, guild).await;
    crate::modules::steam::changed(ctx, guild).await;
    crate::modules::raid::publish::refresh_panel(ctx, guild).await;
    // Minuteurs : un départ efface ceux du membre.
    crate::modules::minuteurs::publish::refresh_panel(ctx, guild).await;
    // Classements : nouveau cycle, cycle clos (distinctions), départ d'un membre.
    crate::modules::stats::panel::refresh(ctx, guild).await;
}

/// Salons d'équipe à suivre après une écriture du site.
pub enum Salons {
    Aucun,
    /// Vocal et fil de ces équipes à mettre à jour (membres, nom).
    Suivre(Vec<String>),
    /// Équipe disparue : son vocal et son fil sont supprimés.
    Retirer(Team),
}

/// Après une écriture du site : salons d'équipe puis panneaux, en tâche de
/// fond pour ne pas faire attendre la réponse.
pub fn after_site_write(ctx: &Context, guild: String, follow: Salons) {
    let ctx = ctx.clone();
    tokio::spawn(async move {
        match follow {
            Salons::Aucun => {}
            Salons::Suivre(teams) => {
                for team in teams {
                    salons::sync(&ctx, &guild, &team).await;
                }
            }
            Salons::Retirer(team) => {
                salons::drop_channels(&ctx, &team).await;
            }
        }
        clan_changed(&ctx, &guild).await;
    });
}

/// Panneau touché par une écriture du site qui ne change ni cycle ni équipe.
pub enum Panneau {
    /// Objectifs, votes, wipe corrigé.
    Cycle,
    /// Créneau d'un membre.
    Equipes,
    /// Compte Steam lié, délié, masqué.
    Steam,
}

/// Rafraîchit un seul panneau en tâche de fond après une écriture du site.
pub fn refresh_in_background(ctx: &Context, guild: String, panneau: Panneau) {
    let ctx = ctx.clone();
    tokio::spawn(async move {
        match panneau {
            Panneau::Cycle => crate::modules::cycle::panel::refresh(&ctx, &guild).await,
            Panneau::Equipes => crate::modules::equipes::panel::refresh(&ctx, &guild).await,
            Panneau::Steam => crate::modules::steam::changed(&ctx, &guild).await,
        }
    });
}
