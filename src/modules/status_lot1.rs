//! État de la configuration des modules du lot 1 (cycle, Steam, équipes,
//! vocaux) pour `/config etat` et le site. Les contrôles sont calculés sans
//! Discord ni base : l'appelant fournit les réglages et dit si chaque salon ou
//! rôle réglé existe encore.

use super::status::{ModuleStatus, module, optional, optional_ref, required, required_ref};
use crate::modules::{cycle::config::CycleConfig, equipes::config::TeamConfig, steam::store, vocaux::service};

/// Un salon ou un rôle réglé existe-t-il encore ? `None` : pas réglé ;
/// `Some(Err(…))` : réglé mais introuvable.
pub type Probe<'a> = &'a dyn Fn(Option<&str>) -> Option<Result<(), String>>;

/// Ce que l'installation du bot fournit, hors réglages du serveur.
#[derive(Clone, Copy, Debug, Default)]
pub struct Deployment {
    /// `STEAM_API_KEY` réglée.
    pub steam_key: bool,
    /// Connexion au site active (`WEB_URL` et `DISCORD_CLIENT_SECRET`).
    pub site: bool,
}

pub fn cycle(config: &CycleConfig, channel: Probe, role: Probe) -> ModuleStatus {
    module(
        "cycle",
        "Cycle",
        true,
        vec![
            required_ref(
                "Panneau « Serveur du clan »",
                channel(config.panel_channel_id.as_deref()),
                "Pas de panneau avec le compte à rebours du wipe.",
                "/config cycle salon_panneau:#…",
            ),
            optional_ref(
                "Rappels du wipe et bilan",
                channel(config.announce_channel_id.as_deref()),
                "Ni rappel 24 h et 1 h avant le wipe, ni bilan publié.",
                "/config cycle salon_annonce:#…",
            ),
            optional_ref(
                "Rôle mentionné dans les rappels",
                role(config.announce_role_id.as_deref()),
                "Les rappels ne mentionnent personne.",
                "/config cycle role:@…",
            ),
        ],
    )
}

pub fn steam(config: &store::Config, deployment: Deployment, channel: Probe) -> ModuleStatus {
    module(
        "steam",
        "Steam",
        true,
        vec![
            required(
                "Clé d'API Steam",
                deployment.steam_key,
                (!deployment.steam_key)
                    .then(|| "Sans clé : liaison possible, mais ni présence en jeu ni temps de jeu.".to_owned()),
                "STEAM_API_KEY dans l'environnement du bot",
            ),
            required(
                "Connexion Steam du site",
                deployment.site,
                (!deployment.site)
                    .then(|| "Sans site, seul le staff peut lier un compte (/steam lier profil:…).".to_owned()),
                "WEB_URL et DISCORD_CLIENT_SECRET dans l'environnement du bot",
            ),
            required_ref(
                "Panneau « Qui est en jeu »",
                channel(config.presence_channel_id.as_deref()),
                "Personne ne voit qui est en jeu sur Discord.",
                "/config steam salon_presence:#…",
            ),
            optional_ref(
                "Panneau « Lier ton compte Steam »",
                channel(config.link_channel_id.as_deref()),
                "Les membres lient leur compte avec /steam lier.",
                "/config steam salon_liaison:#…",
            ),
            optional(
                "Accueil en message privé",
                config.welcome,
                "Les nouveaux Soldats ne reçoivent pas le lien de liaison.",
                "/config steam accueil:True",
            ),
        ],
    )
}

pub fn equipes(config: &TeamConfig, channel: Probe) -> ModuleStatus {
    module(
        "equipes",
        "Équipes",
        true,
        vec![
            required_ref(
                "Panneau des équipes",
                channel(config.panel_channel_id.as_deref()),
                "Les équipes se gèrent avec /equipe seulement.",
                "/config equipes salon:#…",
            ),
            optional_ref(
                "Vocaux d'équipe",
                channel(config.voice_category_id.as_deref()),
                "Pas de vocal privé à 3 places par équipe.",
                "/config equipes categorie_vocaux:…",
            ),
            optional_ref(
                "Fils d'équipe",
                channel(config.thread_channel_id.as_deref()),
                "Pas de fil privé par équipe.",
                "/config equipes salon_fils:#…",
            ),
        ],
    )
}

pub fn vocaux(config: &service::VoiceConfig, channel: Probe) -> ModuleStatus {
    let used = config.hub_channel_id.is_some() || config.category_id.is_some();
    module(
        "vocaux",
        "Vocaux à la demande",
        used,
        vec![
            required_ref(
                "Salon d'entrée",
                channel(config.hub_channel_id.as_deref()),
                "Rejoindre ce salon vocal ouvre un vocal.",
                "/config vocal entree:…",
            ),
            required_ref(
                "Catégorie des vocaux",
                channel(config.category_id.as_deref()),
                "Catégorie où les vocaux sont créés.",
                "/config vocal categorie:…",
            ),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::status::Status;

    /// Salons et rôles connus : « 1 », « 2 »… existent, « 9 » a été supprimé.
    fn probe(id: Option<&str>) -> Option<Result<(), String>> {
        id.map(|id| if id == "9" { Err(format!("{id} introuvable")) } else { Ok(()) })
    }

    fn fixes(status: &ModuleStatus) -> Vec<&str> {
        status.checks.iter().filter_map(|c| c.fix.as_deref()).collect()
    }

    #[test]
    fn a_fresh_server_is_told_what_to_set_up() {
        let cycle = cycle(&CycleConfig::default(), &probe, &probe);
        assert_eq!(cycle.status, Status::Incomplete);
        assert_eq!(
            fixes(&cycle),
            ["/config cycle salon_panneau:#…", "/config cycle salon_annonce:#…", "/config cycle role:@…"]
        );
        let steam = steam(&store::Config::default(), Deployment::default(), &probe);
        assert_eq!(steam.status, Status::Incomplete);
        assert!(fixes(&steam).contains(&"STEAM_API_KEY dans l'environnement du bot"));
        assert_eq!(equipes(&TeamConfig::default(), &probe).status, Status::Incomplete);
        // Vocaux à la demande : facultatifs, non utilisés tant que rien n'est réglé.
        assert_eq!(vocaux(&service::VoiceConfig::default(), &probe).status, Status::Off);
    }

    #[test]
    fn a_complete_setup_is_ready_and_a_deleted_channel_is_flagged() {
        let mut config = CycleConfig { panel_channel_id: Some("1".into()), ..CycleConfig::default() };
        assert_eq!(cycle(&config, &probe, &probe).status, Status::Ok, "le salon d'annonce est facultatif");
        config.announce_channel_id = Some("9".into());
        let flagged = cycle(&config, &probe, &probe);
        assert_eq!(flagged.status, Status::Incomplete, "réglé puis supprimé");
        assert_eq!(flagged.checks[1].detail.as_deref(), Some("9 introuvable"));

        let steam_config = store::Config { presence_channel_id: Some("2".into()), ..store::Config::default() };
        let ready = steam(&steam_config, Deployment { steam_key: true, site: true }, &probe);
        assert_eq!(ready.status, Status::Ok);

        let voice = service::VoiceConfig { hub_channel_id: Some("3".into()), category_id: None };
        assert_eq!(vocaux(&voice, &probe).status, Status::Incomplete, "entrée sans catégorie");
    }
}
