//! Plan de l'assistant d'installation : rôles, catégories, salons et panneaux
//! que le bot propose de créer, chacun « à créer », « rattaché à l'existant »
//! ou décoché. Calculé sans Discord : l'appelant décrit ce qui existe déjà.

/// Nature d'un élément, qui décide comment le créer et quoi rattacher.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Role,
    Category,
    Text,
    Voice,
}

/// Ce que l'assistant fera d'un élément.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    /// À créer, sous ce nom.
    Create,
    /// Rattaché à ce rôle ou ce salon existant.
    Attach(String),
    /// Décoché : ni créé, ni réglé.
    Skip,
}

/// Élément proposé.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    pub key: &'static str,
    pub kind: Kind,
    /// Nom à la création, et nom recherché parmi l'existant.
    pub name: &'static str,
    /// Ce que l'élément règle, en clair.
    pub purpose: &'static str,
    /// Catégorie où le créer.
    pub parent: Option<&'static str>,
}

const fn spec(
    key: &'static str,
    kind: Kind,
    name: &'static str,
    purpose: &'static str,
    parent: Option<&'static str>,
) -> Spec {
    Spec { key, kind, name, purpose, parent }
}

/// Tout ce que l'assistant propose, dans l'ordre de création (catégories
/// avant leurs salons).
pub const SPECS: &[Spec] = &[
    spec("role_membre", Kind::Role, "Soldat", "rôle des membres du clan", None),
    spec("role_lieutenant", Kind::Role, "Lieutenant", "rôle des Lieutenants", None),
    spec("role_lead", Kind::Role, "Lead", "rôle des Leads", None),
    spec("cat_clan", Kind::Category, "ROB RUN", "catégorie des panneaux du clan", None),
    spec("serveur", Kind::Text, "serveur-du-clan", "panneau « Serveur du clan »", Some("cat_clan")),
    spec("annonces", Kind::Text, "annonces-wipe", "rappels du wipe et bilan", Some("cat_clan")),
    spec("en_jeu", Kind::Text, "qui-est-en-jeu", "panneau « Qui est en jeu »", Some("cat_clan")),
    spec("liaison", Kind::Text, "lier-steam", "panneau « Lier ton compte Steam »", Some("cat_clan")),
    spec("equipes", Kind::Text, "equipes", "panneau des équipes et fils d'équipe", Some("cat_clan")),
    spec("cat_vocaux_equipe", Kind::Category, "Vocaux d'équipe", "vocaux privés des équipes", None),
    spec("cat_vocaux", Kind::Category, "Vocaux", "vocaux à la demande", None),
    spec("entree", Kind::Voice, "➕ Créer un vocal", "salon d'entrée des vocaux à la demande", Some("cat_vocaux")),
];

pub fn spec_of(key: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|spec| spec.key == key)
}

/// Rôle ou salon existant sur le serveur.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Existing {
    pub id: String,
    pub kind: Kind,
    pub name: String,
}

/// Plan : un choix par élément, dans l'ordre de `SPECS`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub choices: Vec<(&'static str, Choice)>,
}

/// Noms comparés sans casse, sans espaces ni tirets de bord, emoji compris.
fn same_name(a: &str, b: &str) -> bool {
    let clean = |s: &str| s.trim().trim_matches(|c: char| c == '-' || c == '_').to_lowercase();
    clean(a) == clean(b)
}

impl Plan {
    /// Premier plan : un réglage déjà en place (`configured`, encore existant)
    /// est gardé ; sinon un rôle ou salon du même nom et de la même nature est
    /// rattaché ; sinon l'élément est à créer.
    pub fn propose(existing: &[Existing], configured: &dyn Fn(&str) -> Option<String>) -> Self {
        let choices = SPECS
            .iter()
            .map(|spec| {
                let kept =
                    configured(spec.key).filter(|id| existing.iter().any(|e| &e.id == id && e.kind == spec.kind));
                let named = || {
                    existing.iter().find(|e| e.kind == spec.kind && same_name(&e.name, spec.name)).map(|e| e.id.clone())
                };
                let choice = kept.or_else(named).map_or(Choice::Create, Choice::Attach);
                (spec.key, choice)
            })
            .collect();
        Self { choices }
    }

    pub fn choice(&self, key: &str) -> Option<&Choice> {
        self.choices.iter().find(|(k, _)| *k == key).map(|(_, choice)| choice)
    }

    /// Garde les éléments cochés (`checked`), décoche les autres. Un élément
    /// recoché redevient « à créer ».
    pub fn check(&mut self, checked: &[String]) {
        for (key, choice) in &mut self.choices {
            let on = checked.iter().any(|c| c == key);
            match (on, &*choice) {
                (false, _) => *choice = Choice::Skip,
                (true, Choice::Skip) => *choice = Choice::Create,
                (true, _) => {}
            }
        }
    }

    /// Rattache un élément à un rôle ou salon existant.
    pub fn attach(&mut self, key: &str, id: String) -> bool {
        match self.choices.iter_mut().find(|(k, _)| *k == key) {
            Some((_, choice)) => {
                *choice = Choice::Attach(id);
                true
            }
            None => false,
        }
    }

    /// Lignes du récapitulatif : « ➕ Créer », « 🔗 Rattacher », « ⛔ Ignoré ».
    pub fn summary(&self) -> Vec<String> {
        self.choices
            .iter()
            .filter_map(|(key, choice)| {
                let spec = spec_of(key)?;
                let target = match spec.kind {
                    Kind::Role => "Rôle",
                    Kind::Category => "Catégorie",
                    Kind::Text => "Salon",
                    Kind::Voice => "Vocal",
                };
                Some(match choice {
                    Choice::Create => format!("➕ {target} **{}** à créer — {}", spec.name, spec.purpose),
                    Choice::Attach(id) => {
                        let mention = if spec.kind == Kind::Role { format!("<@&{id}>") } else { format!("<#{id}>") };
                        format!("🔗 {target} {mention} rattaché — {}", spec.purpose)
                    }
                    Choice::Skip => format!("⛔ ~~{target} {}~~ — ignoré", spec.name),
                })
            })
            .collect()
    }

    /// Catégorie parente à utiliser pour créer `key` : celle du plan, si elle
    /// est créée ou rattachée (`resolved` donne les identifiants obtenus).
    pub fn parent_of(&self, key: &str, resolved: &dyn Fn(&str) -> Option<String>) -> Option<String> {
        let parent = spec_of(key)?.parent?;
        match self.choice(parent)? {
            Choice::Skip => None,
            _ => resolved(parent),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn existing(id: &str, kind: Kind, name: &str) -> Existing {
        Existing { id: id.into(), kind, name: name.into() }
    }

    #[test]
    fn a_blank_server_gets_everything_to_create() {
        let plan = Plan::propose(&[], &|_| None);
        assert_eq!(plan.choices.len(), SPECS.len());
        assert!(plan.choices.iter().all(|(_, c)| *c == Choice::Create));
        assert!(SPECS.len() <= 25, "un menu Discord porte 25 options au plus");
    }

    #[test]
    fn what_exists_is_attached_rather_than_duplicated() {
        let server = [
            existing("1", Kind::Role, "soldat"),
            existing("2", Kind::Text, "equipes"),
            // Même nom, autre nature : pas rattaché.
            existing("3", Kind::Voice, "qui-est-en-jeu"),
            existing("4", Kind::Text, "mon-panneau"),
        ];
        // Le panneau du cycle est déjà réglé sur #mon-panneau ; un réglage vers un salon disparu est ignoré.
        let configured = |key: &str| match key {
            "serveur" => Some("4".to_owned()),
            "en_jeu" => Some("99".to_owned()),
            _ => None,
        };
        let plan = Plan::propose(&server, &configured);
        assert_eq!(plan.choice("role_membre"), Some(&Choice::Attach("1".into())));
        assert_eq!(plan.choice("equipes"), Some(&Choice::Attach("2".into())));
        assert_eq!(plan.choice("serveur"), Some(&Choice::Attach("4".into())));
        assert_eq!(plan.choice("en_jeu"), Some(&Choice::Create));
    }

    #[test]
    fn items_can_be_unchecked_rechecked_and_attached() {
        let mut plan = Plan::propose(&[existing("1", Kind::Role, "Soldat")], &|_| None);
        let all: Vec<String> = SPECS.iter().map(|s| s.key.to_owned()).filter(|k| k != "cat_vocaux").collect();
        plan.check(&all);
        assert_eq!(plan.choice("cat_vocaux"), Some(&Choice::Skip));
        assert_eq!(plan.choice("role_membre"), Some(&Choice::Attach("1".into())), "cocher garde le rattachement");
        // Sans catégorie, le salon d'entrée est créé à la racine.
        assert_eq!(plan.parent_of("entree", &|_| Some("7".into())), None);
        assert_eq!(plan.parent_of("serveur", &|_| Some("8".into())), Some("8".into()));

        plan.check(&SPECS.iter().map(|s| s.key.to_owned()).collect::<Vec<_>>());
        assert_eq!(plan.choice("cat_vocaux"), Some(&Choice::Create), "recoché : à créer");
        assert!(plan.attach("equipes", "5".into()));
        assert!(!plan.attach("inconnu", "5".into()));

        let summary = plan.summary().join("\n");
        assert!(summary.contains("🔗 Rôle <@&1> rattaché — rôle des membres du clan"), "{summary}");
        assert!(summary.contains("🔗 Salon <#5> rattaché"), "{summary}");
        assert!(summary.contains("➕ Catégorie **ROB RUN** à créer"), "{summary}");
    }
}
