//! État des panneaux d'information pour `/config etat` et le site : salon de
//! chaque panneau, rôle d'acceptation du règlement, module ticket.

use super::{Kind, service::Panel};
use crate::modules::{
    status::{ModuleStatus, module, optional, optional_ref},
    status_lot1::Probe,
};

/// Commande qui règle le salon d'un panneau.
pub fn channel_fix(kind: Kind) -> String {
    format!("/config infos {}:#…", kind.code())
}

/// `tickets` : le module ticket est configuré (un message privé au bot ouvre un ticket).
pub fn status(panels: &[Panel], accept_role: Option<&str>, channel: Probe, role: Probe, tickets: bool) -> ModuleStatus {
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
    checks.push(optional_ref(
        "Rôle d'acceptation du règlement",
        role(accept_role),
        "« J'accepte » note seulement la date, sans poser de rôle.",
        "/config infos role_acceptation:@…",
    ));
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
        let fresh = status(&panels([None, None, None]), None, &probe, &probe, true);
        assert_eq!(fresh.status, Status::Off);
        assert_eq!(fresh.checks[0].fix.as_deref(), Some("/config infos reglement:#…"));
        assert_eq!(fresh.checks[3].fix.as_deref(), Some("/config infos role_acceptation:@…"));
        let rules = status(&panels([Some("1"), None, None]), None, &probe, &probe, false);
        assert_eq!(rules.status, Status::Ok, "le règlement seul ne demande pas le module ticket");
        let deleted = status(&panels([Some("9"), None, None]), None, &probe, &probe, true);
        assert_eq!(deleted.status, Status::Incomplete, "salon réglé puis supprimé");
    }

    #[test]
    fn help_without_the_ticket_module_is_flagged() {
        let help = status(&panels([None, Some("2"), None]), None, &probe, &probe, false);
        let ticket = help.checks.iter().find(|c| c.label == "Module ticket").expect("contrôle du module ticket");
        assert!(ticket.detail.as_deref().unwrap_or_default().contains("aucun ticket"));
        let ready = status(&panels([None, Some("2"), None]), None, &probe, &probe, true);
        assert!(ready.checks.iter().all(|c| c.detail.as_deref() != ticket.detail.as_deref()));
    }
}
