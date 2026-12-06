//! État de la configuration des modules du lot 2 (ops, alerte raid) pour `/config etat`
//! et le site, calculé comme celui du lot 1 (voir `status_lot1`).

use super::status::{ModuleStatus, module, optional_ref, required, required_ref};
use super::status_lot1::Probe;
use crate::modules::minuteurs::config::TimerConfig;
use crate::modules::ops::config::OpConfig;
use crate::modules::raid::config::RaidConfig;

pub fn ops(config: &OpConfig, channel: Probe) -> ModuleStatus {
    module(
        "ops",
        "Ops",
        true,
        vec![
            required_ref(
                "Salon des ops",
                channel(config.channel_id.as_deref()),
                "Sans lui, les ops ne sont visibles que sur le site.",
                "/config ops salon:#…",
            ),
            optional_ref(
                "Vocaux d'op",
                channel(config.voice_category_id.as_deref()),
                "Pas de vocal ouvert 30 min avant chaque op.",
                "/config ops categorie_vocaux:…",
            ),
        ],
    )
}

/// `role_refusal` : refus de [`defense_role_refusal`](crate::modules::raid::config::defense_role_refusal)
/// pour le rôle réglé.
pub fn raid(config: &RaidConfig, channel: Probe, role: Probe, role_refusal: Option<&str>) -> ModuleStatus {
    let defense = match (role(config.defense_role_id.as_deref()), role_refusal) {
        // Rôle présent mais dangereux : plus personne ne peut l'activer.
        (Some(Ok(())), Some(refusal)) => {
            required("Rôle Défense", false, Some(refusal.to_owned()), "/config raid role_defense:@…")
        }
        (state, _) => required_ref(
            "Rôle Défense",
            state,
            "Sans lui, personne n'est prévenu en premier et l'appel vise tout le rôle membre. Le bot doit avoir \
             « Gérer les rôles », au-dessus de ce rôle, pour l'activer ou le couper.",
            "/config raid role_defense:@…",
        ),
    };
    module(
        "raid",
        "Alerte raid",
        true,
        vec![
            required_ref(
                "Salon d'alerte",
                channel(config.channel_id.as_deref()),
                "Sans lui, pas de panneau ni de message d'alerte : seulement le site et les messages privés.",
                "/config raid salon:#…",
            ),
            defense,
            optional_ref(
                "Vocaux de défense",
                channel(config.voice_category_id.as_deref()),
                "Pas de vocal ouvert à chaque alerte.",
                "/config raid categorie_vocaux:…",
            ),
        ],
    )
}

pub fn minuteurs(config: &TimerConfig, channel: Probe) -> ModuleStatus {
    module(
        "minuteurs",
        "Minuteurs",
        true,
        vec![optional_ref(
            "Salon du tableau",
            channel(config.channel_id.as_deref()),
            "Pas de tableau du clan sur Discord : les minuteurs marchent quand même (commande, site, messages privés).",
            "/config minuteurs salon:#…",
        )],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::status::Status;

    fn probe(id: Option<&str>) -> Option<Result<(), String>> {
        id.map(|id| if id == "9" { Err(format!("{id} introuvable")) } else { Ok(()) })
    }

    #[test]
    fn ops_need_their_channel_and_may_have_voice_channels() {
        let fresh = ops(&OpConfig::default(), &probe);
        assert_eq!(fresh.status, Status::Incomplete);
        assert_eq!(fresh.checks[0].fix.as_deref(), Some("/config ops salon:#…"));
        let ready = OpConfig { channel_id: Some("1".into()), ..OpConfig::default() };
        assert_eq!(ops(&ready, &probe).status, Status::Ok, "les vocaux d'op sont facultatifs");
        let deleted = OpConfig { voice_category_id: Some("9".into()), ..ready };
        assert_eq!(ops(&deleted, &probe).status, Status::Incomplete, "catégorie réglée puis supprimée");
    }

    #[test]
    fn the_raid_alert_needs_its_channel_and_the_defense_role() {
        let fresh = raid(&RaidConfig::default(), &probe, &probe, None);
        assert_eq!(fresh.status, Status::Incomplete);
        assert_eq!(fresh.checks[1].fix.as_deref(), Some("/config raid role_defense:@…"));
        let ready =
            RaidConfig { channel_id: Some("1".into()), defense_role_id: Some("2".into()), ..RaidConfig::default() };
        assert_eq!(raid(&ready, &probe, &probe, None).status, Status::Ok, "les vocaux de défense sont facultatifs");
        // Rôle réglé mais qui ouvre des droits : plus personne ne l'active, l'état le dit.
        let risky = raid(&ready, &probe, &probe, Some("Ce rôle donne des permissions"));
        assert_eq!(risky.status, Status::Incomplete);
        assert!(risky.checks[1].detail.as_deref().unwrap().contains("permissions"));
    }

    #[test]
    fn timers_work_without_their_board_channel() {
        let fresh = minuteurs(&TimerConfig::default(), &probe);
        assert_eq!(fresh.status, Status::Ok);
        assert_eq!(fresh.checks[0].fix.as_deref(), Some("/config minuteurs salon:#…"));
        let deleted = TimerConfig { channel_id: Some("9".into()), ..TimerConfig::default() };
        assert_eq!(minuteurs(&deleted, &probe).status, Status::Incomplete, "salon réglé puis supprimé");
    }
}
