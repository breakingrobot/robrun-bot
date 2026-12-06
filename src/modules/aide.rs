//! `/aide` : ce que le rang de la personne lui permet, et rien d'autre. Les
//! panneaux restent la voie normale ; les commandes en sont le doublon.

use crate::{
    discord::{
        embed::{EmbedBuilder, footer},
        interaction::{Ix, Reply},
    },
    modules::permissions::{self, Perm},
    util::format::field,
};
use anyhow::Result;
use twilight_model::{
    application::{
        command::{Command, CommandType},
        interaction::InteractionContextType,
    },
    guild::Permissions,
};
use twilight_util::builder::command::CommandBuilder;

/// Ce qu'il faut pour voir une ligne de l'aide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// Le droit `Perm` sur ce serveur.
    Perm(Perm),
    /// « Gérer le serveur ».
    Admin,
}

/// Une ligne de l'aide : section, commande, ce qu'elle fait, ce qu'il faut.
pub struct Entry {
    pub section: &'static str,
    pub command: &'static str,
    pub text: &'static str,
    pub need: Need,
}

const fn entry(section: &'static str, command: &'static str, text: &'static str, need: Need) -> Entry {
    Entry { section, command, text, need }
}

use Need::{Admin, Perm as P};

/// Toutes les lignes, dans l'ordre d'affichage.
pub const CATALOGUE: &[Entry] = &[
    entry("🎮 Steam", "/steam lier", "Lier ton compte Steam (connexion Steam sur le site)", P(Perm::SteamVoir)),
    entry("🎮 Steam", "/steam profil", "Compte Steam et temps de jeu d'un membre", P(Perm::SteamVoir)),
    entry("🎮 Steam", "/steam visible", "Masquer ou montrer ton compte aux autres membres", P(Perm::SteamVoir)),
    entry("🎮 Steam", "/steam alerte", "Être prévenu quand un coéquipier lance ROB RUN", P(Perm::SteamVoir)),
    entry("🎮 Steam", "/steam delier", "Délier ton compte (efface ton temps de jeu)", P(Perm::SteamVoir)),
    entry("🎮 Steam", "/steam lier profil: membre:", "Lier le compte d'un membre (secours)", P(Perm::SteamLierAutrui)),
    entry(
        "🗓️ Cycle",
        "/cycle proposer · /cycle voter",
        "Proposer et voter pour le prochain serveur",
        P(Perm::CycleVoter),
    ),
    entry("🗓️ Cycle", "/cycle objectif", "Fixer l'objectif d'un jour du cycle", P(Perm::CycleObjectifs)),
    entry(
        "🗓️ Cycle",
        "/cycle ouvrir · wipe · clore",
        "Déclarer le serveur du clan, corriger le wipe, clore",
        P(Perm::CycleGerer),
    ),
    entry(
        "👥 Équipes",
        "/equipe creer · rejoindre · quitter",
        "Fonder, rejoindre ou quitter une équipe",
        P(Perm::EquipeRejoindre),
    ),
    entry(
        "👥 Équipes",
        "/equipe mon-equipe",
        "Ton équipe ; capitaine : renommer, inviter, retirer",
        P(Perm::EquipeRejoindre),
    ),
    entry("👥 Équipes", "/equipe reserve · creneau", "Réserve du clan, créneau habituel", P(Perm::EquipeRejoindre)),
    entry("👥 Équipes", "/equipe staff · completer · reconduire", "Gérer toutes les équipes", P(Perm::EquipeGerer)),
    entry("📅 Ops", "/op liste", "Ops prévues ; réponds sur le message de chaque op", P(Perm::OpRepondre)),
    entry(
        "📅 Ops",
        "/op absence · absences",
        "Déclarer une absence : les ops de la période te comptent absent",
        P(Perm::OpRepondre),
    ),
    entry("📅 Ops", "/op creer · clore · annuler", "Créer une op, la clore avec son résultat", P(Perm::OpCreer)),
    entry("📅 Ops", "Site · Ops", "Assiduité et absences de tous les membres", P(Perm::OpAssiduite)),
    entry(
        "🚨 Alerte raid",
        "Panneau · Alerte raid",
        "Ta base est attaquée : un clic prévient la Défense",
        P(Perm::RaidAlerter),
    ),
    entry(
        "🚨 Alerte raid",
        "/raid base · bases · defense",
        "Base de ton équipe, bases du cycle, rôle Défense",
        P(Perm::RaidAlerter),
    ),
    entry(
        "🚨 Alerte raid",
        "/raid clore",
        "Clore une alerte avec son issue et le clan attaquant",
        P(Perm::RaidAlerter),
    ),
    entry(
        "🚨 Alerte raid",
        "Toute base, toute alerte",
        "Corriger une base, clore une alerte, passer outre le délai",
        P(Perm::RaidGerer),
    ),
    entry(
        "🏴 Clans adverses",
        "/clan liste · voir",
        "Statut, notes du staff et affrontements des clans",
        P(Perm::ClanVoir),
    ),
    entry(
        "🏴 Clans adverses",
        "/clan ajouter · modifier · note · affrontement",
        "Tenir les fiches des clans à jour",
        P(Perm::ClanGerer),
    ),
    entry("🏴 Clans adverses", "/clan statut · supprimer", "Allié, trêve, neutre ou hostile", P(Perm::ClanStatut)),
    entry(
        "⏱️ Minuteurs",
        "/minuteur lancer · liste · arreter · relancer · ameliorations",
        "Minuteurs de production, message privé quand c'est prêt",
        P(Perm::MinuteurUtiliser),
    ),
    entry("⏱️ Minuteurs", "/minuteur clan", "Minuteurs en cours de tout le clan", P(Perm::MinuteurUtiliser)),
    entry("⏱️ Minuteurs", "/minuteur reglage", "Durées de référence du serveur", P(Perm::MinuteurRegler)),
    entry("⏱️ Minuteurs", "/config minuteurs", "Salon du tableau des minuteurs", Admin),
    entry(
        "🎮 Recherche de mates",
        "Panneau · Chercher des mates",
        "Trouver avec qui jouer ; un vocal s'ouvre quand le groupe est complet",
        P(Perm::MatesChercher),
    ),
    entry(
        "🎮 Recherche de mates",
        "/mates rejoindre · quitter · abonnement · liste",
        "Rejoindre un groupe, être appelé pour une activité, voir qui joue seul",
        P(Perm::MatesChercher),
    ),
    entry("🎮 Recherche de mates", "/mates clore", "Clore toute recherche", P(Perm::MatesGerer)),
    entry(
        "🔔 Notifications",
        "/notifications voir · regler · silence",
        "Message privé, mention ou rien, type par type ; heures de silence",
        P(Perm::NotificationsRegler),
    ),
    entry(
        "🔔 Notifications",
        "/notifications defaut",
        "Façon de prévenir par défaut sur le serveur",
        P(Perm::NotificationsDefauts),
    ),
    entry(
        "📚 Encyclopédie",
        "/encyclopedie braquage · fiche · revente",
        "Braquages (et « Lancer en op »), clés, trocs, prix de revente",
        P(Perm::EncyclopedieConsulter),
    ),
    entry(
        "📚 Encyclopédie",
        "/encyclopedie prison · decodeurs · blanchiment · rentabilite",
        "Calculateurs du jeu",
        P(Perm::EncyclopedieConsulter),
    ),
    entry(
        "📚 Encyclopédie",
        "Panneau · /encyclopedie wiki",
        "Matériel par braquage selon ROB RUN Wiki : perceuses, clés, clé USB",
        P(Perm::EncyclopedieConsulter),
    ),
    entry("📚 Encyclopédie", "Site · Encyclopédie", "Corriger les fiches et le barème", P(Perm::EncyclopedieModifier)),
    entry("📚 Encyclopédie", "/config wiki", "Salon du panneau du matériel (ROB RUN Wiki)", Admin),
    entry("💡 Bons plans", "Panneau · /bonplan", "Proposer, parcourir, voter 👍", P(Perm::BonPlanProposer)),
    entry("💡 Bons plans", "/bonplan attente · valider · refuser", "Relire les propositions", P(Perm::BonPlanValider)),
    entry("💡 Bons plans", "/config bonsplans", "Salon du panneau", Admin),
    entry("🔊 Vocaux", "Salon d'entrée", "Rejoindre le salon d'entrée ouvre ton vocal", P(Perm::VocalCreer)),
    entry("🎫 Tickets", "Bouton du ticket", "Accepter ou refuser une candidature", P(Perm::TicketCandidature)),
    entry("👤 Membres", "Site · Membres", "Fiche des autres membres, comptes masqués", P(Perm::MembreFiche)),
    entry(
        "⚖️ Sanctions",
        "/sanction avertir · noter · lever",
        "Avertir un membre, noter un fait, lever une sanction",
        P(Perm::SanctionGerer),
    ),
    entry("⚖️ Sanctions", "/sanction historique", "Historique des sanctions d'un membre", P(Perm::SanctionVoir)),
    entry("⚙️ Configuration", "/config etat", "Ce qui manque à chaque module", Admin),
    entry("⚙️ Configuration", "/config permission", "Rôles des rangs et niveau de chaque action", Admin),
    entry(
        "⚙️ Configuration",
        "/config cycle · steam · equipes · vocal · ops · raid · sanctions · journal",
        "Salons des panneaux et réglages",
        Admin,
    ),
    entry(
        "🎯 Cibles de raid",
        "Panneau du forum · Nouvelle cible",
        "Repérer une base adverse à partir de tes captures",
        P(Perm::CibleVoir),
    ),
    entry(
        "🎯 Cibles de raid",
        "/cible liste · interet · statut · modifier",
        "Cibles ouvertes, ton intérêt, statut et fiche de tes cibles",
        P(Perm::CibleVoir),
    ),
    entry("🎯 Cibles de raid", "/cible op", "Lancer une op de raid sur une cible", P(Perm::OpCreer)),
    entry("🎯 Cibles de raid", "Toute cible", "Modifier toute cible et son statut, exporter", P(Perm::CibleGerer)),
    entry("⚙️ Configuration", "/config cibles", "Forum des fiches de cibles", Admin),
    entry("⚙️ Configuration", "/config mates", "Salon de la recherche de mates", Admin),
    entry("📰 Annonces", "/annonces liste", "Dernières annonces Steam du jeu (patch notes)", P(Perm::AnnoncesVoir)),
    entry(
        "📰 Annonces",
        "/annonces resume · verifier",
        "Résumer une annonce pour le clan, relever Steam tout de suite",
        P(Perm::AnnoncesGerer),
    ),
    entry("📰 Annonces", "/config annonces", "Salon où publier les annonces Steam", Admin),
    entry(
        "🏆 Classements",
        "Panneau · /stats classement · fiche",
        "Classements par cycle et de tous les temps, résultats du clan",
        P(Perm::StatsVoir),
    ),
    entry("🏆 Classements", "/stats prison", "Déclarer tes années de prison du cycle", P(Perm::StatsDeclarer)),
    entry("🏆 Classements", "/stats prison membre:", "Corriger la déclaration d'un membre", P(Perm::StatsGerer)),
    entry("🏆 Classements", "/config stats", "Salon du panneau des classements", Admin),
    // `/config` n'est visible sur Discord qu'avec « Gérer le serveur » ; le site suit `accueil.regler`.
    entry("👋 Accueil", "/config accueil", "Messages de bienvenue et de départ, salons cités", Admin),
    entry(
        "👋 Accueil",
        "Site · Configuration",
        "Régler l'accueil depuis le site, avec l'aperçu",
        P(Perm::AccueilRegler),
    ),
    entry(
        "📌 Panneaux d'information",
        "/infos modifier · recrutement · acceptations",
        "Règlement, aide et recrutement, qui a accepté",
        P(Perm::InfosRegler),
    ),
    entry("📌 Panneaux d'information", "/config infos", "Salons des panneaux, rôle d'acceptation", Admin),
];

/// Sections et lignes visibles : `can` dit si la personne a un droit, `admin`
/// si elle a « Gérer le serveur ».
pub fn visible(can: &dyn Fn(Perm) -> bool, admin: bool) -> Vec<(&'static str, Vec<String>)> {
    let mut sections: Vec<(&'static str, Vec<String>)> = Vec::new();
    for entry in CATALOGUE {
        let shown = match entry.need {
            Need::Perm(perm) => can(perm),
            Need::Admin => admin,
        };
        if !shown {
            continue;
        }
        let line = format!("`{}` — {}", entry.command, entry.text);
        match sections.last_mut() {
            Some((section, lines)) if *section == entry.section => lines.push(line),
            _ => sections.push((entry.section, vec![line])),
        }
    }
    sections
}

pub fn definition() -> Command {
    CommandBuilder::new("aide", "Ce que tu peux faire avec le bot, selon ton rang", CommandType::ChatInput)
        .contexts([InteractionContextType::Guild])
        .build()
}

pub async fn handle(ix: &Ix) -> Result<()> {
    let grants = permissions::grants(ix).await?;
    let admin = ix.has_permission(Permissions::MANAGE_GUILD);
    let sections = visible(&|perm| grants.as_ref().is_some_and(|g| g.can(perm)), admin);
    let mut embed = EmbedBuilder::new().title("❔ Aide").color(0x5865f2).description(
        "Les panneaux des salons font l'essentiel : boutons et menus, sans commande à retenir. Les commandes \
         ci-dessous en sont le doublon, avec autocomplétion.",
    );
    if sections.is_empty() {
        embed = embed.field(field(
            "Hors du clan",
            "Tu n'as pas encore de rang dans le clan. Écris au bot en message privé pour postuler.",
            false,
        ));
    }
    for (section, lines) in sections {
        embed = embed.field(field(section, lines.join("\n"), false));
    }
    let embed = embed.footer(footer("Seul ce que ton rang permet est affiché.")).build();
    ix.reply(Reply::embed(embed).hidden()).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::permissions::Level;

    /// Droits d'un rang, avec les niveaux par défaut.
    fn rank(level: Level) -> impl Fn(Perm) -> bool {
        move |perm: Perm| perm.default_level() <= level
    }

    fn commands(sections: &[(&str, Vec<String>)]) -> String {
        sections.iter().flat_map(|(_, lines)| lines.clone()).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn a_soldier_sees_his_own_gestures_only() {
        let text = commands(&visible(&rank(Level::Membre), false));
        assert!(text.contains("/equipe creer"), "{text}");
        assert!(text.contains("/cycle proposer"));
        assert!(text.contains("/encyclopedie wiki"), "matériel selon ROB RUN Wiki");
        assert!(!text.contains("/cycle objectif"), "réservé aux Lieutenants");
        assert!(!text.contains("/cycle ouvrir"));
        assert!(!text.contains("/config"));
    }

    #[test]
    fn each_rank_adds_its_gestures() {
        let lieutenant = commands(&visible(&rank(Level::Grade), false));
        assert!(lieutenant.contains("/cycle objectif") && !lieutenant.contains("/cycle ouvrir"));
        let lead = commands(&visible(&rank(Level::Lead), false));
        assert!(lead.contains("/cycle ouvrir") && lead.contains("candidature") && !lead.contains("/config"));
        let admin = commands(&visible(&rank(Level::Admin), true));
        assert!(admin.contains("/config etat") && admin.contains("/config stats") && admin.contains("/config wiki"));
        assert!(visible(&|_| false, false).is_empty(), "hors du clan : rien");
    }

    #[test]
    fn the_help_fits_in_an_embed() {
        let sections = visible(&|_| true, true);
        let total: usize = sections.iter().map(|(s, lines)| s.len() + lines.join("\n").len()).sum();
        assert!(total < 5500, "{total}");
        assert!(sections.iter().all(|(_, lines)| lines.join("\n").chars().count() <= 1024));
        assert!(sections.len() <= 25);
        let defs = definition();
        assert!(defs.description.chars().count() <= 100);
    }

    #[test]
    fn config_accueil_shows_only_to_those_who_see_config() {
        // Niveau de `accueil.regler` abaissé : le site, pas `/config` (masquée sur Discord).
        let welcome = commands(&visible(&|perm| perm == Perm::AccueilRegler, false));
        assert!(welcome.contains("Site · Configuration") && !welcome.contains("/config"), "{welcome}");
        let admin = commands(&visible(&|_| true, true));
        assert!(admin.contains("/config accueil"));
    }
}
