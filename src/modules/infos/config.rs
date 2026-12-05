//! État des panneaux d'information pour `/config etat` et le site : salon de
//! chaque panneau, rôle d'acceptation du règlement (et sa sûreté), module ticket.

use super::{Kind, RoleFacts, accept_role_refusal, service::Panel};
use crate::{
    context::Ctx,
    modules::{
        permissions, sanctions,
        status::{ModuleStatus, module, optional, optional_ref, required},
        status_lot1::Probe,
    },
};
use anyhow::Result;
use twilight_model::id::{
    Id,
    marker::{GuildMarker, RoleMarker},
};

const ROLE_FIX: &str = "/config infos role_acceptation:@…";

/// Refus du rôle d'acceptation `role` d'après la base (rangs, Modo) et le cache
/// du bot (intégration, permissions) : au réglage, au clic et dans `/config etat`.
pub async fn role_refusal(ctx: &Ctx, guild_id: Id<GuildMarker>, role: &str) -> Result<Option<String>> {
    let guild = guild_id.to_string();
    let ranks = permissions::service::roles(&ctx.db, &guild).await?;
    let modo = sanctions::service::modo_role(&ctx.db, &guild).await?;
    let facts = role
        .parse::<Id<RoleMarker>>()
        .ok()
        .and_then(|id| ctx.cache.role(id))
        .map(|cached| RoleFacts { managed: cached.resource().managed, permissions: cached.resource().permissions });
    Ok(accept_role_refusal(role, &guild, &ranks, modo.as_deref(), facts))
}

/// Commande qui règle le salon d'un panneau.
pub fn channel_fix(kind: Kind) -> String {
    format!("/config infos {}:#…", kind.code())
}

/// `role_refusal` : refus de [`accept_role_refusal`] pour le rôle réglé.
/// `tickets` : le module ticket est configuré (un message privé au bot ouvre un ticket).
pub fn status(
    panels: &[Panel],
    accept_role: Option<&str>,
    channel: Probe,
    role: Probe,
    role_refusal: Option<&str>,
    tickets: bool,
) -> ModuleStatus {
    let used = panels.iter().any(|p| p.channel_id.is_some());
    let mut checks: Vec<_> = panels
        .iter()
        .map(|panel| {
            optional_ref(
                &format!("Salon du panneau « {} »", panel.kind.label()),
                channel(panel.channel_id.as_deref()),
                "Panneau non publié.",
                &channel_fix(panel.kind),
            )
        })
        .collect();
    let label = "Rôle d'acceptation du règlement";
    checks.push(match (role(accept_role), role_refusal) {
        // Rôle présent mais devenu dangereux : « J'accepte » ne le pose plus.
        (Some(Ok(())), Some(refusal)) => required(label, false, Some(refusal.to_owned()), ROLE_FIX),
        (state, _) => optional_ref(label, state, "« J'accepte » ne pose aucun rôle.", ROLE_FIX),
    });
    let asks_dm = panels.iter().any(|p| p.kind != Kind::Reglement && p.channel_id.is_some());
    if asks_dm {
        checks.push(optional(
            "Module ticket",
            tickets,
            "Non configuré : les panneaux invitent à écrire au bot, mais aucun ticket ne s'ouvre.",
            "config.ini du module ticket",
        ));
    }
    module("infos", "Panneaux d'information", used, checks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::status::Status;

    fn probe(id: Option<&str>) -> Option<Result<(), String>> {
        id.map(|id| if id == "9" { Err(format!("{id} introuvable")) } else { Ok(()) })
    }

    fn panels(channels: [Option<&str>; 3]) -> Vec<Panel> {
        Kind::ALL
            .into_iter()
            .zip(channels)
            .map(|(kind, channel)| Panel {
                kind,
                channel_id: channel.map(str::to_owned),
                message_id: None,
                title: None,
                body: None,
                image_url: None,
                footer: None,
                open: true,
                updated_by: None,
                updated_at: None,
            })
            .collect()
    }

    #[test]
    fn the_panels_are_optional_and_say_how_to_publish_them() {
        let fresh = status(&panels([None, None, None]), None, &probe, &probe, None, true);
        assert_eq!(fresh.status, Status::Off);
        assert_eq!(fresh.checks[0].fix.as_deref(), Some("/config infos reglement:#…"));
        assert_eq!(fresh.checks[3].fix.as_deref(), Some("/config infos role_acceptation:@…"));
        let rules = status(&panels([Some("1"), None, None]), None, &probe, &probe, None, false);
        assert_eq!(rules.status, Status::Ok, "le règlement seul ne demande pas le module ticket");
        let deleted = status(&panels([Some("9"), None, None]), None, &probe, &probe, None, true);
        assert_eq!(deleted.status, Status::Incomplete, "salon réglé puis supprimé");
    }

    #[test]
    fn help_without_the_ticket_module_is_flagged() {
        let help = status(&panels([None, Some("2"), None]), None, &probe, &probe, None, false);
        let ticket = help.checks.iter().find(|c| c.label == "Module ticket").expect("contrôle du module ticket");
        assert!(ticket.detail.as_deref().unwrap_or_default().contains("aucun ticket"));
        let ready = status(&panels([None, Some("2"), None]), None, &probe, &probe, None, true);
        assert!(ready.checks.iter().all(|c| c.detail.as_deref() != ticket.detail.as_deref()));
    }

    #[test]
    fn an_unsafe_acceptance_role_fails_the_module() {
        let unsafe_role =
            status(&panels([Some("1"), None, None]), Some("5"), &probe, &probe, Some("trop puissant"), true);
        assert_eq!(unsafe_role.status, Status::Incomplete);
        let check =
            unsafe_role.checks.iter().find(|c| c.label.starts_with("Rôle d'acceptation")).expect("contrôle du rôle");
        assert_eq!(check.detail.as_deref(), Some("trop puissant"));
        assert_eq!(check.fix.as_deref(), Some("/config infos role_acceptation:@…"));
        let safe = status(&panels([Some("1"), None, None]), Some("5"), &probe, &probe, None, true);
        assert_eq!(safe.status, Status::Ok);
    }
}
