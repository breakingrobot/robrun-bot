//! Stats et classements : temps de jeu, assiduité aux ops, défenses rejointes
//! et temps de réponse aux alertes raid, années de prison déclarées, temps
//! total relevé sur Steam, résultats collectifs. Classements par cycle et de tous les temps, distinctions de fin
//! de cycle publiées avec le bilan du wipe.
//!
//! Tout est calculé à partir des tables des autres modules (sessions de jeu,
//! réponses aux ops, « J'arrive », relevé Steam quotidien) ; seules les années de prison déclarées ont
//! leur table. Seuls les membres actuels du clan apparaissent.
//!
//! Ce fichier tient les règles pures (classement, ex æquo, distinctions,
//! période d'un cycle, déclaration) ; la base, Discord et le site sont dans les
//! sous-modules.

pub mod commands;
pub mod config;
pub mod interactions;
pub mod panel;
pub mod service;
pub mod views;

use crate::modules::cycle::{JAIL_YEARS_MAX, notice::duration, service::Cycle};
use crate::util::time::DbTime;
use jiff::SignedDuration;
use std::collections::{HashMap, HashSet};

/// Défenses qu'il faut avoir rejointes pour entrer au classement du temps de
/// réponse : une seule réponse rapide ne fait pas un défenseur réactif.
pub const MIN_DEFENSES_FOR_SPEED: usize = 2;
/// Après la clôture d'un cycle, ses années de prison se déclarent encore
/// pendant ce délai (le staff corrige sans limite).
pub const DECLARE_GRACE_HOURS: i64 = 48;
/// Lignes d'un classement montrées sur Discord (le site montre tout).
pub const DISCORD_TOP: usize = 10;
/// D'où vient le classement « Temps total Steam ».
pub const STEAM_NOTE: &str = "Temps total du compte Steam, relevé chaque jour : les détails de jeu privés et les \
                              comptes masqués ne sont pas classés. Le temps mesuré par le bot reste celui des cycles.";

/// Catégorie de classement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    TempsDeJeu,
    Assiduite,
    Defenses,
    Reactivite,
    Prison,
    /// Temps total du compte relevé sur Steam, quelle que soit la période.
    TempsSteam,
}

impl Category {
    pub const ALL: [Self; 6] =
        [Self::TempsDeJeu, Self::Assiduite, Self::Defenses, Self::Reactivite, Self::Prison, Self::TempsSteam];

    pub fn code(self) -> &'static str {
        match self {
            Self::TempsDeJeu => "temps_de_jeu",
            Self::Assiduite => "assiduite",
            Self::Defenses => "defenses",
            Self::Reactivite => "reactivite",
            Self::Prison => "prison",
            Self::TempsSteam => "temps_steam",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|category| category.code().eq_ignore_ascii_case(code.trim()))
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::TempsDeJeu => "Temps de jeu",
            Self::Assiduite => "Assiduité aux ops",
            Self::Defenses => "Défenses rejointes",
            Self::Reactivite => "Temps de réponse aux alertes",
            Self::Prison => "Années de prison",
            Self::TempsSteam => "Temps total Steam",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Self::TempsDeJeu => "⏱️",
            Self::Assiduite => "📋",
            Self::Defenses => "🛡️",
            Self::Reactivite => "⚡",
            Self::Prison => "⛓️",
            Self::TempsSteam => "🎮",
        }
    }

    /// Distinction de fin de cycle du premier de la catégorie ; `None` pour le
    /// temps relevé sur Steam, qui ne dit rien du cycle.
    pub fn award(self) -> Option<&'static str> {
        match self {
            Self::TempsDeJeu => Some("Pilier du serveur"),
            Self::Assiduite => Some("Toujours présent"),
            Self::Defenses => Some("Rempart"),
            Self::Reactivite => Some("Éclair"),
            Self::Prison => Some("Taulard"),
            Self::TempsSteam => None,
        }
    }

    /// La valeur vaut pour tous les temps, quelle que soit la période montrée
    /// (temps total du compte Steam).
    pub fn all_time_only(self) -> bool {
        self == Self::TempsSteam
    }

    /// Le temps de réponse se classe du plus petit au plus grand.
    pub fn lower_is_better(self) -> bool {
        self == Self::Reactivite
    }

    /// Valeur lisible : `12 h 05 min`, `4 ops`, `3 défenses`, `45 s`, `40 ans`.
    pub fn display(self, value: i64) -> String {
        let plural = |n: i64, one: &str, many: &str| format!("{n} {}", if n > 1 { many } else { one });
        match self {
            Self::TempsDeJeu => duration(SignedDuration::from_secs(value)),
            Self::Assiduite => plural(value, "op", "ops"),
            Self::Defenses => plural(value, "défense", "défenses"),
            Self::Reactivite => seconds(value),
            Self::Prison => plural(value, "an", "ans"),
            Self::TempsSteam => hours(value),
        }
    }
}

/// Long temps de jeu en heures, comme Steam : `45 min`, `312 h 05 min`.
pub fn hours(value: i64) -> String {
    let minutes = value.max(0) / 60;
    if minutes < 60 { format!("{minutes} min") } else { format!("{} h {:02} min", minutes / 60, minutes % 60) }
}

/// Délai court lisible : `45 s`, `2 min 05 s`, `1 h 10 min`.
pub fn seconds(value: i64) -> String {
    let value = value.max(0);
    match value {
        0..60 => format!("{value} s"),
        60..3600 => format!("{} min {:02} s", value / 60, value % 60),
        _ => duration(SignedDuration::from_secs(value)),
    }
}

/// Chiffres bruts d'un membre sur une période.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Figures {
    /// Temps de jeu, en secondes.
    pub playtime: i64,
    /// Ops closes (hors annulées) où le membre a répondu Présent ou Retard.
    pub ops_attended: i64,
    /// Délai de chaque « J'arrive » depuis le lancement de l'alerte, en secondes.
    pub responses: Vec<i64>,
    /// Années de prison déclarées.
    pub jail_years: i64,
    /// Temps total du compte relevé sur Steam, en secondes ; `None` sans relevé
    /// lisible (jamais relevé, détails de jeu privés, compte masqué).
    pub steam_total: Option<i64>,
}

impl Figures {
    /// Valeur classée dans une catégorie ; `None` : absent du classement.
    pub fn value(&self, category: Category) -> Option<i64> {
        let positive = |value: i64| (value > 0).then_some(value);
        match category {
            Category::TempsDeJeu => positive(self.playtime),
            Category::Assiduite => positive(self.ops_attended),
            Category::Defenses => positive(self.responses.len() as i64),
            Category::Reactivite => {
                (self.responses.len() >= MIN_DEFENSES_FOR_SPEED).then(|| median(&self.responses)).flatten()
            }
            Category::Prison => positive(self.jail_years),
            Category::TempsSteam => self.steam_total.and_then(positive),
        }
    }
}

/// Médiane (inférieure pour un nombre pair de valeurs : on n'invente pas de délai).
pub fn median(values: &[i64]) -> Option<i64> {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let len = sorted.len();
    if len == 0 { None } else { Some(sorted[(len - 1) / 2]) }
}

/// Une ligne de classement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ranked {
    /// Rang, partagé par les ex æquo (1, 1, 3).
    pub rank: usize,
    pub user: String,
    pub value: i64,
}

/// Classement d'une catégorie, limité aux membres actuels du clan.
pub fn rank(figures: &HashMap<String, Figures>, members: &HashSet<String>, category: Category) -> Vec<Ranked> {
    let mut lines: Vec<(String, i64)> = figures
        .iter()
        .filter(|(user, _)| members.contains(*user))
        .filter_map(|(user, figures)| figures.value(category).map(|value| (user.clone(), value)))
        .collect();
    lines.sort_by(|a, b| {
        let order = if category.lower_is_better() { a.1.cmp(&b.1) } else { b.1.cmp(&a.1) };
        order.then_with(|| a.0.cmp(&b.0))
    });
    let mut ranked: Vec<Ranked> = Vec::with_capacity(lines.len());
    for (index, (user, value)) in lines.into_iter().enumerate() {
        let rank = match ranked.last() {
            Some(previous) if previous.value == value => previous.rank,
            _ => index + 1,
        };
        ranked.push(Ranked { rank, user, value });
    }
    ranked
}

/// Distinction de fin de cycle : les premiers d'une catégorie (ex æquo compris).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Award {
    pub category: Category,
    pub users: Vec<String>,
    pub value: i64,
}

impl Award {
    /// Ligne du bilan : `🛡️ **Rempart** — <@1>, <@2> (3 défenses)`.
    pub fn line(&self) -> String {
        self.summary(usize::MAX)
    }

    /// Ligne résumée : les `shown` premiers ex æquo, puis leur nombre
    /// (`<@1>, <@2>, <@3> et 12 autres`) ; une mention n'est jamais coupée.
    pub fn summary(&self, shown: usize) -> String {
        let mut users = self.users.iter().take(shown).map(|user| format!("<@{user}>")).collect::<Vec<_>>().join(", ");
        match self.users.len().saturating_sub(shown) {
            0 => {}
            1 => users.push_str(" et 1 autre"),
            rest => users.push_str(&format!(" et {rest} autres")),
        }
        format!(
            "{} **{}** — {users} ({})",
            self.category.emoji(),
            self.category.award().unwrap_or_default(),
            self.category.display(self.value)
        )
    }
}

/// Distinctions d'un cycle, une par catégorie où quelqu'un est classé.
pub fn awards(figures: &HashMap<String, Figures>, members: &HashSet<String>) -> Vec<Award> {
    Category::ALL
        .into_iter()
        .filter(|category| category.award().is_some())
        .filter_map(|category| {
            let board = rank(figures, members, category);
            let first = board.first()?;
            let users = board.iter().take_while(|line| line.rank == 1).map(|line| line.user.clone()).collect();
            Some(Award { category, users, value: first.value })
        })
        .collect()
}

/// Période d'un cycle : de l'ouverture au wipe, ou à la clôture si le staff l'a
/// close avant, ou à `now` s'il est en cours.
pub fn window(cycle: &Cycle, now: DbTime) -> (DbTime, DbTime) {
    let end = cycle.wipe_at.min(cycle.closed_at.unwrap_or(now));
    (cycle.opened_at, end.max(cycle.opened_at))
}

/// Cycle montré par défaut : celui en cours dont le wipe est le plus proche,
/// sinon le dernier clos. `cycles` : en cours et clos, dans n'importe quel ordre.
pub fn default_cycle(cycles: &[Cycle]) -> Option<&Cycle> {
    let active = cycles.iter().filter(|c| c.closed_at.is_none()).min_by_key(|c| (c.wipe_at, c.id.clone()));
    active.or_else(|| last_closed(cycles))
}

/// Dernier cycle clos : le panneau rappelle ses distinctions jusqu'au wipe suivant.
pub fn last_closed(cycles: &[Cycle]) -> Option<&Cycle> {
    cycles.iter().filter(|c| c.closed_at.is_some()).max_by_key(|c| (c.closed_at, c.id.clone()))
}

/// Les années d'un cycle se déclarent tant qu'il est en cours et pendant
/// [`DECLARE_GRACE_HOURS`] après sa clôture ; le staff corrige toujours.
pub fn may_declare(cycle: &Cycle, manager: bool, now: DbTime) -> Result<(), String> {
    match cycle.closed_at {
        Some(closed) if !manager && now.0 >= closed.0 + SignedDuration::from_hours(DECLARE_GRACE_HOURS) => Err(
            format!("Ce cycle est clos depuis plus de {DECLARE_GRACE_HOURS} h : demande à un Lieutenant de corriger."),
        ),
        _ => Ok(()),
    }
}

/// Vérifie un nombre d'années saisi (0 efface la déclaration).
pub fn parse_years(years: i64) -> Result<i64, String> {
    if (0..=i64::from(JAIL_YEARS_MAX)).contains(&years) {
        Ok(years)
    } else {
        Err(format!("Indique entre 0 et {JAIL_YEARS_MAX} ans de prison (le maximum d'un wipe)."))
    }
}

/// Années saisies dans le formulaire du panneau (texte libre).
pub fn parse_typed_years(raw: &str) -> Result<i64, String> {
    match raw.trim().parse::<i64>() {
        Ok(years) => parse_years(years),
        Err(_) => parse_years(-1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::cycle::service::WipeSource;

    fn at(day: i8, hour: i8) -> DbTime {
        crate::util::time::utc(2026, 12, day, hour, 0, 0)
    }

    fn members(ids: &[&str]) -> HashSet<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }

    fn figures(rows: &[(&str, Figures)]) -> HashMap<String, Figures> {
        rows.iter().map(|(user, figures)| ((*user).to_owned(), figures.clone())).collect()
    }

    fn played(seconds: i64) -> Figures {
        Figures { playtime: seconds, ..Figures::default() }
    }

    #[test]
    fn categories_round_trip_through_their_code() {
        for category in Category::ALL {
            assert_eq!(Category::from_code(category.code()), Some(category));
        }
        assert_eq!(Category::from_code(" Prison "), Some(Category::Prison));
        assert_eq!(Category::from_code("kills"), None);
    }

    #[test]
    fn values_read_naturally() {
        assert_eq!(Category::TempsDeJeu.display(3600 * 12 + 300), "12 h 05 min");
        assert_eq!(Category::Assiduite.display(1), "1 op");
        assert_eq!(Category::Assiduite.display(4), "4 ops");
        assert_eq!(Category::Defenses.display(3), "3 défenses");
        assert_eq!(Category::Reactivite.display(45), "45 s");
        assert_eq!(Category::Reactivite.display(125), "2 min 05 s");
        assert_eq!(Category::Prison.display(40), "40 ans");
    }

    #[test]
    fn ties_share_their_rank_and_the_next_one_skips() {
        let all = figures(&[("u1", played(600)), ("u2", played(900)), ("u3", played(600)), ("u4", played(60))]);
        let board = rank(&all, &members(&["u1", "u2", "u3", "u4"]), Category::TempsDeJeu);
        let lines: Vec<(usize, &str)> = board.iter().map(|line| (line.rank, line.user.as_str())).collect();
        assert_eq!(lines, [(1, "u2"), (2, "u1"), (2, "u3"), (4, "u4")]);
    }

    #[test]
    fn only_current_members_with_something_to_show_are_ranked() {
        let all = figures(&[("u1", played(600)), ("parti", played(9000)), ("u2", played(0))]);
        let board = rank(&all, &members(&["u1", "u2"]), Category::TempsDeJeu);
        assert_eq!(board, [Ranked { rank: 1, user: "u1".into(), value: 600 }]);
    }

    #[test]
    fn the_fastest_defender_needs_a_few_defenses_and_ranks_first() {
        let fast_once = Figures { responses: vec![5], ..Figures::default() };
        let quick = Figures { responses: vec![40, 20, 300], ..Figures::default() };
        let slow = Figures { responses: vec![90, 120], ..Figures::default() };
        let all = figures(&[("once", fast_once), ("quick", quick), ("slow", slow)]);
        let everyone = members(&["once", "quick", "slow"]);
        let board = rank(&all, &everyone, Category::Reactivite);
        let lines: Vec<(&str, i64)> = board.iter().map(|line| (line.user.as_str(), line.value)).collect();
        assert_eq!(lines, [("quick", 40), ("slow", 90)], "médiane, une seule défense ne classe pas");
        let defenses = rank(&all, &everyone, Category::Defenses);
        assert_eq!(defenses.first().map(|line| (line.user.as_str(), line.value)), Some(("quick", 3)));
    }

    #[test]
    fn the_median_of_an_even_count_is_the_lower_middle() {
        assert_eq!(median(&[]), None);
        assert_eq!(median(&[7]), Some(7));
        assert_eq!(median(&[30, 10, 20, 40]), Some(20));
    }

    #[test]
    fn awards_go_to_the_first_of_each_category_ties_included() {
        let all = figures(&[
            ("u1", Figures { playtime: 600, jail_years: 40, ..Figures::default() }),
            ("u2", Figures { playtime: 600, ops_attended: 2, ..Figures::default() }),
            ("parti", Figures { playtime: 9000, ..Figures::default() }),
        ]);
        let awards = awards(&all, &members(&["u1", "u2"]));
        let summary: Vec<(Category, Vec<&str>)> =
            awards.iter().map(|a| (a.category, a.users.iter().map(String::as_str).collect())).collect();
        assert_eq!(
            summary,
            [
                (Category::TempsDeJeu, vec!["u1", "u2"]),
                (Category::Assiduite, vec!["u2"]),
                (Category::Prison, vec!["u1"]),
            ]
        );
        assert_eq!(awards[2].line(), "⛓️ **Taulard** — <@u1> (40 ans)");
    }

    #[test]
    fn a_long_tie_is_summed_up_without_cutting_a_mention() {
        let users = (1..=15).map(|n| format!("u{n}")).collect();
        let tie = Award { category: Category::Assiduite, users, value: 2 };
        assert_eq!(tie.summary(3), "📋 **Toujours présent** — <@u1>, <@u2>, <@u3> et 12 autres (2 ops)");
        let four = Award { users: tie.users[..4].to_vec(), ..tie.clone() };
        assert!(four.summary(3).contains("<@u3> et 1 autre (2 ops)"));
        let two = Award { users: tie.users[..2].to_vec(), ..tie };
        assert_eq!(two.summary(3), two.line(), "rien à résumer");
    }

    fn cycle(id: &str, opened: DbTime, closed: Option<DbTime>) -> Cycle {
        let mut cycle = Cycle::sample(id, WipeSource::Computed, opened, crate::modules::cycle::wipe_after(opened));
        cycle.closed_at = closed;
        cycle
    }

    #[test]
    fn the_steam_total_ranks_all_time_and_wins_no_award() {
        let all = figures(&[
            ("u1", Figures { steam_total: Some(90 * 3600), playtime: 600, ..Figures::default() }),
            ("u2", Figures { steam_total: Some(12 * 3600 + 300), ..Figures::default() }),
            ("prive", Figures { steam_total: None, playtime: 60, ..Figures::default() }),
            ("jamais", Figures { steam_total: Some(0), ..Figures::default() }),
        ]);
        let everyone = members(&["u1", "u2", "prive", "jamais"]);
        let board = rank(&all, &everyone, Category::TempsSteam);
        let lines: Vec<(&str, i64)> = board.iter().map(|line| (line.user.as_str(), line.value)).collect();
        assert_eq!(lines, [("u1", 90 * 3600), ("u2", 12 * 3600 + 300)], "sans relevé ni temps : pas classé");
        assert_eq!(Category::TempsSteam.display(12 * 3600 + 300), "12 h 05 min");
        assert!(Category::TempsSteam.all_time_only() && !Category::TempsDeJeu.all_time_only());
        // Le temps relevé sur Steam ne fait pas de distinction de cycle.
        let awarded: Vec<Category> = awards(&all, &everyone).iter().map(|a| a.category).collect();
        assert_eq!(awarded, [Category::TempsDeJeu]);
        assert_eq!(Category::TempsSteam.award(), None);
    }

    #[test]
    fn a_cycle_runs_from_its_opening_to_its_wipe_its_closing_or_now() {
        let running = cycle("a", at(1, 18), None);
        assert_eq!(window(&running, at(3, 12)), (at(1, 18), at(3, 12)));
        assert_eq!(window(&running, at(20, 0)), (at(1, 18), at(8, 18)), "wipe passé, pas encore clos");
        let early = cycle("b", at(1, 18), Some(at(5, 0)));
        assert_eq!(window(&early, at(20, 0)), (at(1, 18), at(5, 0)));
    }

    #[test]
    fn the_default_cycle_is_the_next_wipe_or_else_the_last_closed() {
        let later = cycle("later", at(3, 18), None);
        let sooner = cycle("sooner", at(1, 18), None);
        let old = cycle("old", at(1, 0), Some(at(2, 0)));
        let recent = cycle("recent", at(1, 0), Some(at(4, 0)));
        let all = [later.clone(), old.clone(), sooner.clone(), recent.clone()];
        assert_eq!(default_cycle(&all).map(|c| c.id.as_str()), Some("c-sooner"));
        assert_eq!(default_cycle(&[old, recent]).map(|c| c.id.as_str()), Some("c-recent"));
        assert_eq!(default_cycle(&[]), None);
    }

    #[test]
    fn after_the_wipe_the_panel_recalls_the_last_closed_cycle() {
        let old = cycle("old", at(1, 0), Some(at(2, 0)));
        let recent = cycle("recent", at(1, 0), Some(at(4, 0)));
        let next = cycle("next", at(4, 1), None);
        let all = [old.clone(), next.clone(), recent.clone()];
        assert_eq!(default_cycle(&all).map(|c| c.id.as_str()), Some("c-next"), "le panneau passe au nouveau cycle");
        assert_eq!(last_closed(&all).map(|c| c.id.as_str()), Some("c-recent"), "et rappelle le cycle clos");
        assert_eq!(last_closed(&[next]), None);
    }

    #[test]
    fn years_are_declared_until_two_days_after_the_closing() {
        let running = cycle("a", at(1, 18), None);
        assert_eq!(may_declare(&running, false, at(5, 0)), Ok(()));
        let closed = cycle("b", at(1, 18), Some(at(8, 18)));
        assert_eq!(may_declare(&closed, false, at(10, 17)), Ok(()));
        let refused = may_declare(&closed, false, at(10, 18)).unwrap_err();
        assert!(refused.contains("Lieutenant"), "{refused}");
        assert_eq!(may_declare(&closed, true, at(30, 0)), Ok(()), "le staff corrige toujours");
    }

    #[test]
    fn declared_years_stay_within_a_wipe() {
        assert_eq!(parse_years(0), Ok(0));
        assert_eq!(parse_years(40), Ok(40));
        assert!(parse_years(41).is_err());
        assert!(parse_years(-1).is_err());
        assert_eq!(parse_typed_years(" 12 "), Ok(12));
        assert!(parse_typed_years("douze").unwrap_err().contains("entre 0 et 40"));
        assert!(parse_typed_years("41").is_err());
    }
}
