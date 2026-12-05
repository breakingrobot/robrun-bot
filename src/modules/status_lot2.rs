//! État de la configuration des modules du lot 2 (ops) pour `/config etat`
//! et le site, calculé comme celui du lot 1 (voir `status_lot1`).

use super::status::{ModuleStatus, module, optional_ref, required_ref};
use super::status_lot1::Probe;
use crate::modules::ops::config::OpConfig;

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
}
