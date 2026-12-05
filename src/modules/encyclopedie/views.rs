//! Rendu de l'encyclopédie sur Discord, sans base ni réseau : fiches et
//! résultats des calculateurs.

use super::{
    Bareme, DecoderPlan, Jail, Kind, duration_label, laundering_minutes, level_percent, profit, service::Fiche,
};
use crate::{
    modules::cycle::{JAIL_YEAR_COST, JAIL_YEARS_MAX},
    util::{format::format_price, ids::encode_custom_id},
};

pub const NAMESPACE: &str = "encyclopedie";

/// `custom_id` d'un composant de l'encyclopédie.
pub fn cid(action: &str, id: &str) -> String {
    encode_custom_id(NAMESPACE, action, id, None)
}

fn money(value: i64) -> String {
    format!("{} $", format_price(value as f64))
}

/// Pied de fiche : date de vérification et provenance.
fn dated(fiche: &Fiche) -> String {
    let mut line = format!("-# Vérifiée le {}", fiche.checked_on.strftime("%d/%m/%Y"));
    if let Some(source) = &fiche.source {
        line.push_str(&format!(" · {source}"));
    }
    line
}

/// Ce qui n'est pas connu se dit tel quel, plutôt qu'un chiffre inventé.
const UNKNOWN: &str = "inconnu (à compléter sur le site)";

/// Fiche d'un braquage : butin, temps, matériel, rentabilité, clés.
pub fn heist(fiche: &Fiche, players: i64) -> String {
    let mut lines = vec![format!("## {} {}", Kind::Braquage.emoji(), fiche.name)];
    lines.push(format!("Butin : **{}**", fiche.price.map_or(UNKNOWN.to_owned(), money)));
    lines.push(format!(
        "Temps pour tout ouvrir : **{}**",
        fiche.duration_seconds.map_or(UNKNOWN.to_owned(), duration_label)
    ));
    let material = fiche.material();
    lines.push(format!("Matériel : {}", if material.is_empty() { UNKNOWN.to_owned() } else { material.join(", ") }));
    if let Some(gain) = profit(fiche.price, fiche.duration_seconds, players) {
        lines.push(format!(
            "Rentabilité : **{} par minute**, {} chacun à {}",
            money(gain.per_minute),
            money(gain.per_player),
            players.clamp(1, 3)
        ));
    }
    push_notes(&mut lines, fiche);
    lines.push(dated(fiche));
    lines.join("\n")
}

fn push_notes(lines: &mut Vec<String>, fiche: &Fiche) {
    if let Some(notes) = &fiche.notes {
        lines.push(format!("📝 {notes}"));
    }
}

/// Toute autre fiche : objet, troc, clé, carte. `heists` : braquages qui
/// demandent cet objet ou cette clé.
pub fn fiche(fiche: &Fiche, heists: &[&str]) -> String {
    let kind = fiche.kind();
    let mut lines = vec![format!("## {} {}", kind.emoji(), fiche.name), format!("-# {}", kind.label())];
    match kind {
        Kind::Braquage => return heist(fiche, 3),
        Kind::Objet => {
            lines
                .push(format!("Prix de revente (notoriété 1) : **{}**", fiche.price.map_or(UNKNOWN.to_owned(), money)));
        }
        Kind::Troc => {
            lines.push(format!("Lenny demande : **{}**", fiche.gives.as_deref().unwrap_or(UNKNOWN)));
        }
        Kind::Carte => {
            if let Some(url) = &fiche.url {
                lines.push(format!("🔗 <{url}>"));
            }
        }
        Kind::Cle => {}
    }
    if !heists.is_empty() {
        lines.push(format!("Sert pour : {}", heists.join(", ")));
    }
    push_notes(&mut lines, fiche);
    lines.push(dated(fiche));
    lines.join("\n")
}

/// Revente d'un objet selon la notoriété, avec la ligne de chaque niveau.
/// `cargo` : multiplicateur du cargo plutôt que celui des objets volés.
pub fn resale(fiche: &Fiche, quantity: i64, level: i64, cargo: bool, bareme: &Bareme) -> String {
    let Some(price) = fiche.price else {
        return format!(
            "Le prix de revente de **{}** n'est pas connu : un lieutenant le complète sur le site (Encyclopédie).",
            fiche.name
        );
    };
    let level = level.clamp(1, 5);
    let (percents, what) = if cargo { (&bareme.cargo_percent, " (cargo)") } else { (&bareme.stolen_percent, "") };
    let total = super::bag_value(price, quantity, level_percent(percents, level));
    let mut lines =
        vec![format!("💵 **{quantity} × {}**{what} au niveau de notoriété {level} : **{}**", fiche.name, money(total))];
    let others: Vec<String> = (1..=5)
        .map(|l| {
            let value = money(super::bag_value(price, quantity, level_percent(percents, l)));
            if l == level { format!("**N{l} {value}**") } else { format!("N{l} {value}") }
        })
        .collect();
    lines.push(others.join(" · "));
    lines.push("-# Le site additionne tout un sac. Notoriété de départ : 1 en trio, 2 en duo, 4 en solo.".to_owned());
    lines.push(dated(fiche));
    lines.join("\n")
}

/// Années de prison pour l'argent détenu au wipe.
pub fn jail(money_held: i64, result: Jail) -> String {
    let mut text = format!("⛓️ **{}** au wipe → **{} an(s) de prison**.", money(money_held), result.years);
    match result.next_year_in {
        Some(missing) => text.push_str(&format!(" Encore {} pour l'année suivante.", money(missing))),
        None => text.push_str(&format!(" C'est le plafond ({JAIL_YEARS_MAX} ans par serveur de jeu et par jour).")),
    }
    text.push_str(&format!("\n-# 1 an par {} possédés au wipe.", money(JAIL_YEAR_COST)));
    text
}

/// Décodeurs à poser pour une défense donnée.
pub fn decoders(defense: i64, plan: Option<DecoderPlan>) -> String {
    let Some(plan) = plan else {
        if defense > super::DEFENSE_MAX {
            return format!("🔓 Défense **{defense}** : trop élevée pour le calcul ({} au plus).", super::DEFENSE_MAX);
        }
        return format!(
            "🔓 Défense **{defense}** : tes décodeurs ne suffisent pas. Les décodeurs ne s'achètent pas : il en faut d'autres."
        );
    };
    let parts: Vec<String> = ["I", "II", "III"]
        .iter()
        .zip(plan.counts)
        .filter(|(_, count)| *count > 0)
        .map(|(tier, count)| format!("{count} × décodeur {tier}"))
        .collect();
    if parts.is_empty() {
        return "🔓 Défense **0** : rien à poser.".to_owned();
    }
    format!(
        "🔓 Défense **{defense}** : {} (−{}), **{}** de pose.",
        parts.join(", "),
        plan.removed,
        duration_label(plan.seconds)
    )
}

/// Temps de blanchiment d'un montant.
pub fn laundering(amount: i64, bareme: &Bareme) -> String {
    match laundering_minutes(amount, bareme.laundering_per_hour) {
        Some(minutes) => format!(
            "🧺 Blanchir **{}** au bureau nu : environ **{}** (à {} par heure, continue hors ligne).",
            money(amount),
            duration_label(minutes * 60),
            money(bareme.laundering_per_hour)
        ),
        None => "Le débit de blanchiment n'est pas réglé : un lieutenant le complète sur le site.".to_owned(),
    }
}

/// Braquages classés par dollars par minute.
pub fn ranking(fiches: &[Fiche], players: i64) -> String {
    let mut ranked: Vec<(&Fiche, super::Profit)> = fiches
        .iter()
        .filter(|f| f.kind() == Kind::Braquage)
        .filter_map(|f| profit(f.price, f.duration_seconds, players).map(|p| (f, p)))
        .collect();
    if ranked.is_empty() {
        return "Aucun braquage n'a de butin et de durée connus : complète les fiches sur le site.".to_owned();
    }
    ranked.sort_by(|a, b| b.1.per_minute.cmp(&a.1.per_minute).then_with(|| a.0.name.cmp(&b.0.name)));
    let mut lines = vec![format!("📈 **Rentabilité des braquages** (à {})", players.clamp(1, 3))];
    lines.extend(ranked.iter().take(15).enumerate().map(|(index, (fiche, gain))| {
        format!(
            "{}. **{}** — {} / min · {} chacun",
            index + 1,
            fiche.name,
            money(gain.per_minute),
            money(gain.per_player)
        )
    }));
    lines.join("\n")
}

/// Braquages dont le matériel cite `name` (clé ou objet).
pub fn heists_using<'a>(fiches: &'a [Fiche], name: &str) -> Vec<&'a str> {
    fiches
        .iter()
        .filter(|f| f.kind() == Kind::Braquage && f.material().iter().any(|m| m.eq_ignore_ascii_case(name)))
        .map(|f| f.name.as_str())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::encyclopedie::{UNLIMITED, decoder_plan, jail as jail_of};

    fn sample(kind: Kind, name: &str, price: Option<i64>, seconds: Option<i64>, material: &str) -> Fiche {
        Fiche::sample(kind, name, price, seconds, material)
    }

    #[test]
    fn a_heist_shows_its_loot_time_material_and_profit() {
        let bank = sample(Kind::Braquage, "Looty Bay Bank", Some(424_000), Some(378), "ID Card\nDrill\nMini Drill");
        let text = heist(&bank, 3);
        assert!(text.contains("424\u{202f}000 $"), "{text}");
        assert!(text.contains("6 min 18 s"), "{text}");
        assert!(text.contains("ID Card, Drill, Mini Drill"), "{text}");
        assert!(text.contains("67\u{202f}301 $ par minute"), "{text}");
        assert!(text.contains("Vérifiée le 20/11/2026"), "{text}");
        let unknown = heist(&sample(Kind::Braquage, "Musée", None, None, ""), 3);
        assert!(unknown.contains("Butin : **inconnu"), "{unknown}");
        assert!(!unknown.contains("Rentabilité"), "{unknown}");
    }

    #[test]
    fn keys_list_the_heists_that_need_them() {
        let list = [
            sample(Kind::Braquage, "Police Station", None, None, "Keycard\nID Card"),
            sample(Kind::Braquage, "Art Gallery", None, None, "keycard"),
            sample(Kind::Cle, "Keycard", None, None, ""),
        ];
        assert_eq!(heists_using(&list, "Keycard"), ["Police Station", "Art Gallery"]);
        assert!(fiche(&list[2], &heists_using(&list, "Keycard")).contains("Sert pour : Police Station, Art Gallery"));
    }

    #[test]
    fn resale_depends_on_notoriety_and_says_when_the_price_is_unknown() {
        let bareme = Bareme::default();
        let watch = sample(Kind::Objet, "Montre", Some(1000), None, "");
        let text = resale(&watch, 3, 4, false, &bareme);
        assert!(text.contains("4\u{202f}050 $"), "{text}");
        assert!(text.contains("**N4 4\u{202f}050 $**"), "{text}");
        // Cargo : son propre multiplicateur (×1,15 au niveau 4), comme sur le site.
        let cargo = resale(&watch, 3, 4, true, &bareme);
        assert!(cargo.contains("3\u{202f}450 $") && cargo.contains("cargo"), "{cargo}");
        let drill = sample(Kind::Objet, "Drill", None, None, "");
        assert!(resale(&drill, 1, 1, false, &bareme).contains("n'est pas connu"));
    }

    #[test]
    fn calculators_answer_in_plain_french() {
        assert!(jail(3_250_000, jail_of(3_250_000)).contains("6 an(s) de prison"));
        assert!(jail(30_000_000, jail_of(30_000_000)).contains("plafond"));
        let bareme = Bareme::default();
        let text = decoders(11, decoder_plan(11, UNLIMITED, &bareme));
        assert!(text.contains("2 × décodeur II, 1 × décodeur III (−11)"), "{text}");
        assert!(text.contains("36 s"), "{text}");
        assert!(decoders(11, None).contains("ne suffisent pas"));
        assert!(laundering(162_000, &bareme).contains("1 h 00 min"), "{}", laundering(162_000, &bareme));
    }

    #[test]
    fn the_ranking_orders_heists_by_money_per_minute() {
        let list = [
            sample(Kind::Braquage, "Cottage No. 5", Some(8_504), Some(74), ""),
            sample(Kind::Braquage, "Looty Bay Bank", Some(424_000), Some(378), ""),
            sample(Kind::Braquage, "Musée", None, None, ""),
        ];
        let text = ranking(&list, 3);
        let bank = text.find("Looty Bay Bank").unwrap();
        let cottage = text.find("Cottage No. 5").unwrap();
        assert!(bank < cottage, "{text}");
        assert!(!text.contains("Musée"), "{text}");
    }
}
