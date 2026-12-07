//! Embeds du wiki, en français : fiche d'une cible (matériel, portes) et
//! panneau « Matériel par braquage ». Chaque embed porte les crédits exigés
//! par le wiki : « ROB RUN Wiki », lien actif vers la page source (lien du
//! titre et bouton), version du jeu, date de vérification, et la mention de
//! ce que le bot a changé (traduit, reformaté et totalisé). Les textes du wiki
//! arrivent déjà neutralisés (Markdown, mentions, liens nus : `parse::text`).

use super::{Kind, Target, Tool, item_label, need_label, parse, phrase, plain, service::site_version};
use crate::{
    discord::{
        components::{row, select_option, string_select},
        embed::{EmbedBuilder, footer},
        site,
    },
    util::{
        format::{bounded_lines, field, truncate},
        ids::encode_custom_id,
    },
};
use twilight_model::channel::message::{Component, Embed, component::SelectMenuOption};

pub const NAMESPACE: &str = "wiki";
/// Couleur des embeds du wiki.
const COLOR: u32 = 0xc0392b;
/// Portes détaillées au plus sur une fiche (25 champs par embed, 6000 caractères).
const DOORS_SHOWN: usize = 10;
/// Total d'un embed (titre, description, champs, pied), avec une marge.
const EMBED_TOTAL: usize = 5900;
/// Place gardée pour le champ « … autres portes ».
const MORE_RESERVE: usize = 60;
/// Description d'un embed : 4096 caractères, en octets par prudence.
const DESCRIPTION_MAX: usize = 4000;
/// Panneau : les deux descriptions tiennent ensemble dans 5300 octets (les
/// deux embeds, titres et crédits compris, dans 6000 caractères). Les
/// braquages ont droit à 1700 octets, plus ce que les bâtiments laissent ;
/// les bâtiments prennent ce que les braquages n'utilisent pas. Chacun dans
/// la limite d'une description.
const SUMMARY_TOTAL: usize = 5300;
const SUMMARY_HEISTS: usize = 1700;
/// Options d'un menu déroulant.
const MENU_MAX: usize = 25;
/// Texte du bouton vers la page source.
pub const WIKI_BUTTON: &str = "Voir sur ROB RUN Wiki";
/// Cibles du wiki citées au plus sous une fiche de l'encyclopédie (lignes et boutons).
pub const WIKI_LINKS_MAX: usize = 2;

pub fn cid(action: &str, id: &str) -> String {
    encode_custom_id(NAMESPACE, action, id, None)
}

/// `2026-11-13` → `13/11/2026`.
pub fn date_label(iso: &str) -> String {
    let mut parts = iso.trim().splitn(3, '-');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(year), Some(month), Some(day)) if year.len() == 4 => format!("{day}/{month}/{year}"),
        _ => iso.trim().to_owned(),
    }
}

/// Pied des crédits. `checked` : dates de vérification des pages citées ;
/// `from_heists` : la version vient des pages des braquages (celles des
/// bâtiments n'en donnent pas).
pub fn credits(version: Option<&str>, checked: &[&str], from_heists: bool) -> String {
    let version = match version {
        None => "de version du jeu inconnue".to_owned(),
        Some(v) if from_heists => format!("de la version du jeu {v} (indiquée sur les pages des braquages)"),
        Some(v) => format!("de la version du jeu {v}"),
    };
    let mut dates: Vec<&str> = checked.iter().copied().filter(|d| !d.trim().is_empty()).collect();
    dates.sort_unstable();
    dates.dedup();
    let when = match (dates.first(), dates.last()) {
        (Some(first), Some(last)) if first == last => format!("vérifiées le {}", date_label(first)),
        (Some(first), Some(last)) => format!("vérifiées du {} au {}", date_label(first), date_label(last)),
        _ => "date de vérification inconnue".to_owned(),
    };
    format!("Source : ROB RUN Wiki · données {version} {when} · traduites, reformatées et totalisées par le bot")
}

/// Crédits d'une seule page.
fn target_credits(target: &Target) -> String {
    let checked: Vec<&str> = target.checked_on.as_deref().into_iter().collect();
    credits(target.game_version.as_deref(), &checked, target.version_from_heists)
}

/// Bouton lien vers la page source.
pub fn wiki_button(url: &str) -> Component {
    site::link_button(url.to_owned(), WIKI_BUTTON)
}

/// « 3 mini-perceuses ».
fn counted(count: u32, one: &str, many: &str) -> String {
    format!("{count} {}", if count > 1 { many } else { one })
}

/// Matériel en une ligne, perceuses en gras : « 🔩 **1 perceuse** · 🪛 **3
/// mini-perceuses** · 🔑 2 clés · 💾 clé USB 2 pts ».
pub fn kit_line(target: &Target) -> String {
    let kit = target.kit();
    let mut parts = Vec::new();
    let drills = kit.count(&[Tool::Drill]);
    if drills > 0 {
        parts.push(format!("{} **{}**", Tool::Drill.emoji(), counted(drills, "perceuse", "perceuses")));
    }
    let minis = kit.count(&[Tool::MiniDrill]);
    if minis > 0 {
        parts.push(format!("{} **{}**", Tool::MiniDrill.emoji(), counted(minis, "mini-perceuse", "mini-perceuses")));
    }
    let cards = kit.count(&[Tool::IdCard, Tool::Keycard]);
    if cards > 0 {
        parts.push(format!("{} {}", Tool::IdCard.emoji(), counted(cards, "carte", "cartes")));
    }
    let keys = kit.count(&[Tool::RoomKey, Tool::SafeKey]);
    if keys > 0 {
        parts.push(format!("{} {}", Tool::RoomKey.emoji(), counted(keys, "clé", "clés")));
    }
    if let Some(usb) = usb_short(kit.usb_points, kit.usb_unspecified) {
        parts.push(format!("{} clé USB {usb}", Tool::Usb.emoji()));
    }
    let others = kit.count(&[Tool::GlassCutter, Tool::Jammer, Tool::Other]);
    if others > 0 {
        parts.push(format!("{} {}", Tool::Other.emoji(), counted(others, "autre objet", "autres objets")));
    }
    if parts.is_empty() { "rien à apporter".to_owned() } else { parts.join(" · ") }
}

/// Points de clé USB en bref : « 2 pts », « (points non précisés) ».
fn usb_short(points: u32, unspecified: bool) -> Option<String> {
    let counted = (points > 0).then(|| format!("{points} pt{}", if points > 1 { "s" } else { "" }));
    match (counted, unspecified) {
        (None, false) => None,
        (None, true) => Some("(points non précisés)".to_owned()),
        (Some(counted), false) => Some(counted),
        (Some(counted), true) => Some(format!("{counted} + points non précisés")),
    }
}

/// Matériel détaillé, une ligne par objet, perceuses d'abord et en gras.
pub fn kit_lines(target: &Target) -> Vec<String> {
    let kit = target.kit();
    let mut lines: Vec<String> = kit
        .needs
        .iter()
        .map(|need| {
            let line = format!("{} × {}", need.count, item_label(&need.name));
            match need.tool {
                Tool::Drill | Tool::MiniDrill => format!("{} **{line}**", need.tool.emoji()),
                tool => format!("{} {line}", tool.emoji()),
            }
        })
        .collect();
    let usb = match (kit.usb_points, kit.usb_unspecified) {
        (0, false) => None,
        (0, true) => Some("points non précisés".to_owned()),
        (points, false) => Some(format!("{points} point(s)")),
        (points, true) => Some(format!("{points} point(s) + points non précisés")),
    };
    if let Some(usb) = usb {
        lines.push(format!("{} {} : {usb}", Tool::Usb.emoji(), item_label("USB Hacking Tool")));
    }
    lines
}

/// Rubrique du wiki, traduite si elle est connue.
fn category(target: &Target) -> Option<String> {
    target.category.as_deref().map(|c| phrase(c, 1))
}

/// Lieu : bâtiment et district.
fn place(target: &Target) -> Option<String> {
    let parts: Vec<&str> = [target.location.as_deref(), target.district.as_deref()].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// Ce qu'il faut pour commencer un braquage.
fn needs_line(target: &Target) -> Option<String> {
    (!target.needs.is_empty()).then(|| target.needs.iter().map(|n| need_label(n)).collect::<Vec<_>>().join(", "))
}

/// Une porte : ce qu'elle ouvre, ce qu'elle cache, ce qu'il faut apporter.
fn door_field(door: &super::Door) -> (String, String) {
    let mut lines = Vec::new();
    if let Some(opens) = &door.opens {
        lines.push(format!("Ouvre : {}", phrase(opens, 1)));
    }
    if !door.behind.is_empty() {
        let behind: Vec<String> =
            door.behind.iter().map(|b| format!("{} {}", b.count, phrase(&b.what, b.count))).collect();
        lines.push(format!("Derrière : {}", behind.join(", ")));
    }
    for bring in &door.bring {
        let line = match (bring.count, bring.points_per) {
            (_, Some(per)) => format!("À apporter : {} ({per} point(s) par ordinateur)", item_label(&bring.item)),
            (_, None) if Tool::of(&bring.item) == Tool::Usb => {
                format!("À apporter : {} (points non précisés)", item_label(&bring.item))
            }
            (count, None) => format!("À apporter : {} × {}", count.unwrap_or(1), item_label(&bring.item)),
        };
        lines.push(line);
    }
    if !door.inside.is_empty() {
        lines.push(format!("Butin : {}", door.inside.join(", ")));
    }
    if lines.is_empty() {
        lines.push("Rien de plus indiqué.".to_owned());
    }
    (truncate(&format!("🔓 {}", item_label(&door.opener)), 256), truncate(&lines.join("\n"), 1024))
}

/// Fiche complète d'une cible.
pub fn detail(target: &Target) -> Embed {
    let emoji = match target.kind {
        Kind::Heist => "💰",
        Kind::Building => "🏢",
    };
    let mut description = Vec::new();
    if let Some(category) = category(target) {
        description.push(format!("-# {category}"));
    }
    if let Some(place) = place(target) {
        description.push(format!("📍 {place}"));
    }
    if let Some(status) = target.status {
        description.push(format!("{} {}", status.emoji(), status.label()));
    }
    if let Some(needs) = needs_line(target) {
        description.push(format!("🎒 Pour commencer : **{needs}**"));
    }
    let kit = kit_lines(target);
    let mut embed = EmbedBuilder::new()
        .title(truncate(&format!("{emoji} {}", target.full_label()), 256))
        .url(target.url.clone())
        .color(COLOR)
        .field(field(
            "🛠️ Matériel à apporter",
            if kit.is_empty() {
                "Aucune porte verrouillée indiquée par le wiki.".to_owned()
            } else {
                truncate(&kit.join("\n"), 1024)
            },
            false,
        ));
    if !description.is_empty() {
        embed = embed.description(truncate(&description.join("\n"), DESCRIPTION_MAX));
    }
    // 6000 caractères pour tout l'embed : les portes se partagent ce qui reste
    // (comptés en octets, un majorant).
    let credits = target_credits(target);
    let used =
        target.full_label().len() + description.iter().map(|l| l.len() + 1).sum::<usize>() + credits.len() + 1100;
    let mut left = EMBED_TOTAL.saturating_sub(used);
    let mut shown = 0;
    for door in target.doors.iter().take(DOORS_SHOWN) {
        let (name, value) = door_field(door);
        if name.len() + value.len() + MORE_RESERVE > left {
            break;
        }
        left -= name.len() + value.len();
        embed = embed.field(field(name, value, false));
        shown += 1;
    }
    if target.doors.len() > shown {
        let more = target.doors.len() - shown;
        embed = embed.field(field("…", format!("{more} autre(s) porte(s) sur la page du wiki."), false));
    }
    embed.footer(footer(credits)).build()
}

/// Ordre du panneau et du menu : perceuses, puis mini-perceuses, puis nom.
fn by_drills(a: &&Target, b: &&Target) -> std::cmp::Ordering {
    let key = |t: &Target| {
        let kit = t.kit();
        (std::cmp::Reverse(kit.count(&[Tool::Drill])), std::cmp::Reverse(kit.count(&[Tool::MiniDrill])))
    };
    key(a).cmp(&key(b)).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
}

/// Pages citées par un groupe de cibles ; la version est celle des pages des
/// braquages, dite comme telle pour un groupe de bâtiments.
fn group_credits(targets: &[&Target], version: Option<&str>) -> String {
    let dates: Vec<&str> = targets.iter().filter_map(|t| t.checked_on.as_deref()).collect();
    credits(version, &dates, targets.iter().any(|t| t.kind == Kind::Building))
}

/// Lien actif vers la page d'une cible : texte inerte sans barre oblique
/// (Discord affiche les échappements dans un lien masqué).
fn linked(target: &Target) -> String {
    format!("**[{}]({})**", target.link_label(), target.url)
}

/// Panneau « Matériel par braquage » : les bâtiments à portes verrouillées,
/// puis les braquages et événements. Chaque nom renvoie vers sa page.
pub fn summary(targets: &[Target]) -> Vec<Embed> {
    let version = site_version(targets);
    let mut buildings: Vec<&Target> = targets.iter().filter(|t| t.kind == Kind::Building).collect();
    buildings.sort_by(by_drills);
    let heists: Vec<&Target> = targets.iter().filter(|t| t.kind == Kind::Heist).collect();
    if buildings.is_empty() && heists.is_empty() {
        return vec![
            EmbedBuilder::new()
                .title("🛠️ Matériel par braquage")
                .color(COLOR)
                .description("Première lecture de ROB RUN Wiki en cours : ce panneau se remplira tout seul.")
                .footer(footer("Source : ROB RUN Wiki"))
                .build(),
        ];
    }
    let more = |n: usize| format!("… et {n} autre(s) : `/encyclopedie wiki`");
    let heist_lines: Vec<String> = heists
        .iter()
        .map(|t| {
            let status = t.status.map(|s| format!("{} ", s.emoji())).unwrap_or_default();
            let location = t.location.as_deref().map(|l| format!(" · {l}")).unwrap_or_default();
            let mut line = format!("{status}{}{location}", linked(t));
            if let Some(needs) = needs_line(t) {
                line.push_str(&format!(" — pour commencer : {needs}"));
            }
            if !t.doors.is_empty() {
                line.push_str(&format!(" — {}", kit_line(t)));
            }
            line
        })
        .collect();
    let legend = "-# Perceuse = Drill · mini-perceuse = Mini Drill · carte = ID Card, Keycard · \
                  clé = Room Key, Safe Key · clé USB = USB Hacking Tool";
    let lines: Vec<String> = buildings
        .iter()
        .map(|t| {
            let district = t.district.as_deref().map(|d| format!(" · {d}")).unwrap_or_default();
            format!("{}{district} — {}", linked(t), kit_line(t))
        })
        .collect();
    // Place que demanderaient tous les bâtiments : le reste revient aux braquages.
    let buildings_need = legend.len() + 2 + lines.iter().map(|l| l.len() + 1).sum::<usize>();
    let heists_budget =
        SUMMARY_TOTAL.saturating_sub(buildings_need.min(DESCRIPTION_MAX)).clamp(SUMMARY_HEISTS, DESCRIPTION_MAX);
    let heists_body = bounded_lines(&heist_lines, heists_budget, more);
    let budget = SUMMARY_TOTAL.saturating_sub(heists_body.len()).min(DESCRIPTION_MAX) - legend.len() - 2;
    let body = bounded_lines(&lines, budget, more);
    let mut embeds = vec![
        EmbedBuilder::new()
            .title("🛠️ Matériel par braquage")
            .color(COLOR)
            .description(format!("{legend}\n\n{body}"))
            .footer(footer(group_credits(&buildings, version.as_deref())))
            .build(),
    ];
    if !heists.is_empty() {
        embeds.push(
            EmbedBuilder::new()
                .title("💰 Braquages et événements")
                .color(COLOR)
                .description(heists_body)
                .footer(footer(group_credits(&heists, version.as_deref())))
                .build(),
        );
    }
    embeds
}

/// Menus du panneau, un par sorte de cible (25 options au plus chacun) : les
/// bâtiments par perceuses, puis les braquages et événements.
fn menu_groups(targets: &[Target]) -> [(Kind, Vec<&Target>); 2] {
    let mut buildings: Vec<&Target> = targets.iter().filter(|t| t.kind == Kind::Building).collect();
    buildings.sort_by(by_drills);
    let heists: Vec<&Target> = targets.iter().filter(|t| t.kind == Kind::Heist).collect();
    [(Kind::Building, buildings), (Kind::Heist, heists)]
}

/// Option du menu : nom, lieu et matériel en bref.
fn menu_option(target: &Target) -> SelectMenuOption {
    // Discord affiche les menus tels quels : sans les échappements Markdown.
    let mut option = select_option(truncate(&target.plain_label(), 100), target.slug.clone());
    let kit = target.kit();
    let mut parts: Vec<String> = place(target).into_iter().collect();
    let minis = kit.count(&[Tool::MiniDrill]);
    let drills = kit.count(&[Tool::Drill]);
    if drills > 0 {
        parts.push(counted(drills, "perceuse", "perceuses"));
    }
    if minis > 0 {
        parts.push(counted(minis, "mini-perceuse", "mini-perceuses"));
    }
    if parts.is_empty() {
        parts.push(category(target).unwrap_or_else(|| "Braquage".to_owned()));
    }
    option.description = Some(truncate(&plain(&parts.join(" · ")), 100));
    option
}

/// Texte d'un menu : il dit quand il ne montre pas toutes ses cibles (25
/// options au plus chez Discord).
fn menu_placeholder(kind: Kind, shown: usize, total: usize) -> String {
    let what = match kind {
        Kind::Building => "Détail d'un bâtiment",
        Kind::Heist => "Détail d'un braquage ou événement",
    };
    if shown < total {
        format!("{what} ({shown} sur {total}, les autres : /encyclopedie wiki)")
    } else {
        what.to_owned()
    }
}

/// Composants du panneau : un menu « Détail d'un bâtiment » et un menu
/// « Détail d'un braquage ou événement », chacun sur sa ligne (rien sans cible).
pub fn panel_components(targets: &[Target]) -> Vec<Component> {
    menu_groups(targets)
        .into_iter()
        .filter(|(_, group)| !group.is_empty())
        .map(|(kind, group)| {
            let options: Vec<SelectMenuOption> = group.iter().take(MENU_MAX).map(|t| menu_option(t)).collect();
            let placeholder = menu_placeholder(kind, options.len(), group.len());
            let id = match kind {
                Kind::Building => "buildings",
                Kind::Heist => "heists",
            };
            row(vec![Component::SelectMenu(string_select(cid("detail", id), &placeholder, options))])
        })
        .collect()
}

/// Ce qui distingue une cible de ses homonymes, en texte brut (bouton, ou
/// lien après [`parse::link_text`]) : « Est · Downtown », « Sunny Beach ».
fn tag(target: &Target) -> Option<String> {
    let qualifier = target.qualifier.as_ref().map(|q| q.plain());
    let district = target.district.as_deref().map(plain);
    let parts: Vec<String> = [qualifier, district].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// Boutons vers les pages des cibles de l'encart (les [`WIKI_LINKS_MAX`]
/// premières) ; s'il y en a plusieurs, chacun dit laquelle il ouvre
/// (« Voir sur ROB RUN Wiki (Est · Downtown) », texte brut, 80 caractères au plus).
pub fn wiki_buttons(targets: &[&Target]) -> Vec<Component> {
    let several = targets.len() > 1;
    targets
        .iter()
        .take(WIKI_LINKS_MAX)
        .map(|target| match tag(target).filter(|_| several) {
            Some(tag) => site::link_button(target.url.clone(), &truncate(&format!("{WIKI_BUTTON} ({tag})"), 80)),
            None => wiki_button(&target.url),
        })
        .collect()
}

/// Encart « Selon ROB RUN Wiki » sous une fiche de braquage de
/// l'encyclopédie : le matériel du wiki, à côté de la fiche du staff (qui
/// n'est jamais modifiée). Crédits juste sous le titre, puis
/// [`WIKI_LINKS_MAX`] cibles au plus : la fiche peut tronquer la fin, jamais
/// les crédits.
pub fn encyclopedia_note(targets: &[&Target]) -> Option<String> {
    if targets.is_empty() {
        return None;
    }
    let dates: Vec<&str> = targets.iter().filter_map(|t| t.checked_on.as_deref()).collect();
    let source = targets.iter().find(|t| t.game_version.is_some());
    let version = source.and_then(|t| t.game_version.as_deref());
    let from_heists = source.is_some_and(|t| t.version_from_heists);
    let mut lines =
        vec!["### 📖 Selon ROB RUN Wiki".to_owned(), format!("-# {}", credits(version, &dates, from_heists))];
    let several = targets.len() > 1;
    for target in targets.iter().take(WIKI_LINKS_MAX) {
        let label = match tag(target).filter(|_| several) {
            Some(tag) => parse::link_text(&format!("{} ({tag})", plain(&target.name))),
            None => target.link_label(),
        };
        // Le nom de la page, à part : un lien masqué n'a pas de code.
        let page = target.page().map(|page| format!(" · `{page}`")).unwrap_or_default();
        // `<…>` : lien actif, sans aperçu de la page sous la réponse.
        lines.push(format!("[{label}](<{}>){page} : {}", target.url, kit_line(target)));
    }
    if targets.len() > WIKI_LINKS_MAX {
        lines.push(format!("… et {} autre(s) : `/encyclopedie wiki`", targets.len() - WIKI_LINKS_MAX));
    }
    Some(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::wiki::{
        Availability,
        homonyms::Qualifier,
        tests::{door, target},
    };

    fn bank() -> Target {
        let mut bank = target(
            "buildings/test_bank",
            Kind::Building,
            "Test Bank",
            vec![
                door("Drill", &[(3, "large safes"), (12, "deposit boxes")], &[("Mini Drill", Some(3), None)]),
                door("ID Card Test Bank", &[], &[]),
            ],
        );
        bank.doors[0].opens = Some("the vault".into());
        bank.doors[0].inside = vec!["Gold Bar".into()];
        bank.category = Some("Large Business".into());
        bank
    }

    fn station() -> Target {
        target(
            "buildings/test_station",
            Kind::Building,
            "Test Station",
            vec![
                door(
                    "Room Key Test Station",
                    &[(1, "large safe"), (1, "computer to hack")],
                    &[("Mini Drill", Some(1), None), ("USB Hacking Tool", None, Some(2))],
                ),
                door("Safe Key Test Station", &[], &[]),
            ],
        )
    }

    fn vault() -> Target {
        let mut vault = target("robberies/test-vault", Kind::Heist, "Test Vault", Vec::new());
        vault.status = Some(Availability::Unavailable);
        vault.needs = vec!["Drill".into(), "Jammer (cannot be obtained)".into()];
        vault.location = Some("Test Bank".into());
        vault
    }

    fn valid(embed: &Embed) {
        twilight_validate::embed::embed(embed).unwrap_or_else(|error| panic!("embed refusé : {error}"));
    }

    #[test]
    fn credits_name_the_wiki_the_game_version_the_date_and_the_changes() {
        assert_eq!(
            credits(Some("0.7.0"), &["2026-11-13"], false),
            "Source : ROB RUN Wiki · données de la version du jeu 0.7.0 vérifiées le 13/11/2026 · traduites, \
             reformatées et totalisées par le bot"
        );
        assert!(
            credits(Some("0.7.0"), &["2026-11-13"], true)
                .contains("version du jeu 0.7.0 (indiquée sur les pages des braquages) vérifiées le 13/11/2026"),
            "bâtiment : la version vient des braquages"
        );
        assert!(
            credits(Some("0.7.0"), &["2026-11-13", "2026-11-10", "2026-11-13"], false)
                .contains("du 10/11/2026 au 13/11/2026")
        );
        assert!(credits(None, &[], true).contains("de version du jeu inconnue date de vérification inconnue"));
        let mut bank = bank();
        bank.version_from_heists = true;
        assert!(detail(&bank).footer.unwrap().text.contains("(indiquée sur les pages des braquages)"));
    }

    #[test]
    fn a_target_embed_puts_drills_first_and_links_its_source_page() {
        let embed = detail(&bank());
        valid(&embed);
        assert_eq!(embed.url.as_deref(), Some("https://robrunwiki.com/en/buildings/test_bank/"), "lien actif");
        assert_eq!(embed.title.as_deref(), Some("🏢 Test Bank"));
        let kit = &embed.fields[0];
        assert_eq!(kit.name, "🛠️ Matériel à apporter");
        assert_eq!(
            kit.value,
            "🔩 **1 × Perceuse (Drill)**\n🪛 **3 × Mini-perceuse (Mini Drill)**\n💳 1 × Carte d'identité (ID Card Test Bank)"
        );
        let drill = &embed.fields[1];
        assert_eq!(drill.name, "🔓 Perceuse (Drill)");
        assert_eq!(
            drill.value,
            "Ouvre : la salle forte\nDerrière : 3 grands coffres, 12 coffres de dépôt\nÀ apporter : 3 × Mini-perceuse \
             (Mini Drill)\nButin : Gold Bar"
        );
        assert!(embed.description.as_deref().unwrap().contains("Grand commerce"));
        let footer = embed.footer.unwrap().text;
        assert!(
            footer.starts_with("Source : ROB RUN Wiki")
                && footer.contains("0.7.0")
                && footer.contains("traduites, reformatées et totalisées")
        );
    }

    #[test]
    fn the_usb_key_is_counted_in_points() {
        let embed = detail(&station());
        valid(&embed);
        assert!(embed.fields[0].value.contains("💾 Clé USB de piratage (USB Hacking Tool) : 2 point(s)"));
        assert!(
            embed.fields[1]
                .value
                .contains("À apporter : Clé USB de piratage (USB Hacking Tool) (2 point(s) par ordinateur)")
        );
        assert_eq!(kit_line(&station()), "🪛 **1 mini-perceuse** · 🔑 2 clés · 💾 clé USB 2 pts");
    }

    #[test]
    fn a_usb_key_without_points_is_shown_not_dropped() {
        let mut station = station();
        station.doors[0].bring[1].points_per = None;
        let embed = detail(&station);
        assert!(embed.fields[0].value.contains("💾 Clé USB de piratage (USB Hacking Tool) : points non précisés"));
        assert!(
            embed.fields[1].value.contains("À apporter : Clé USB de piratage (USB Hacking Tool) (points non précisés)")
        );
        assert_eq!(kit_line(&station), "🪛 **1 mini-perceuse** · 🔑 2 clés · 💾 clé USB (points non précisés)");
    }

    #[test]
    fn escaped_wiki_text_stays_inert_in_links_and_plain_in_menus() {
        let mut evil = station();
        evil.name = crate::modules::wiki::parse::neutralize("[x](https://evil) @everyone");
        let embeds = summary(std::slice::from_ref(&evil));
        let line = embeds[0].description.as_deref().unwrap();
        // Texte de lien masqué : inerte sans barre oblique (Discord les y affiche).
        assert!(
            line.contains(
                "**[x(https:\u{200b}//evil) @\u{200b}everyone](https://robrunwiki.com/en/buildings/test_station/)**"
            ),
            "{line}"
        );
        assert!(!line.contains('\\'), "{line}");
        let components = panel_components(&[evil]);
        let Component::ActionRow(row) = &components[0] else { panic!("une ligne") };
        let Component::SelectMenu(menu) = &row.components[0] else { panic!("un menu") };
        assert_eq!(menu.options.as_ref().unwrap()[0].label, "[x](https://evil) @everyone", "menu : texte brut");
    }

    #[test]
    fn a_heist_embed_says_what_starts_it_and_its_status() {
        let embed = detail(&vault());
        valid(&embed);
        let description = embed.description.unwrap();
        assert!(description.contains("🔴 Indisponible"), "{description}");
        assert!(description.contains("Pour commencer : **Drill, Jammer (impossible à obtenir)**"), "{description}");
        assert!(description.contains("📍 Test Bank · Downtown"), "{description}");
        assert_eq!(embed.fields[0].value, "Aucune porte verrouillée indiquée par le wiki.");
    }

    #[test]
    fn a_huge_page_still_fits_in_one_embed() {
        let mut big = bank();
        let long = "x".repeat(300);
        big.doors = (0..30)
            .map(|i| {
                let mut d =
                    door(&format!("Room Key {i} {long}"), &[(2, "large safes")], &[("Mini Drill", Some(2), None)]);
                d.inside = vec![long.clone(); 10];
                d
            })
            .collect();
        let embed = detail(&big);
        valid(&embed);
        assert!(twilight_validate::embed::chars(&embed) <= 6000);
    }

    #[test]
    fn a_huge_page_with_a_long_qualifier_still_fits() {
        let mut big = bank();
        big.name = "B".into();
        big.qualifier = Some(Qualifier::Readable("q".repeat(250)));
        let long = "x".repeat(1000);
        big.doors = (0..10).map(|i| door(&format!("Room Key {i}"), &[(1, long.as_str())], &[])).collect();
        let embed = detail(&big);
        valid(&embed);
        assert!(twilight_validate::embed::chars(&embed) <= 6000);
    }

    #[test]
    fn the_heists_take_the_room_left_by_few_buildings() {
        let embeds = summary(&wiki_like(3, 20));
        embeds.iter().for_each(valid);
        let total: usize = embeds.iter().map(twilight_validate::embed::chars).sum();
        assert!(total <= 6000, "{total}");
        assert_eq!(announced(embeds[1].description.as_deref().unwrap()), 0, "20 braquages tiennent");
        assert_eq!(announced(embeds[0].description.as_deref().unwrap()), 0);
    }

    // Relecture : un bouton par homonyme, chacun dit lequel il ouvre.
    #[test]
    fn each_encyclopedia_button_names_its_homonym() {
        let label = |component: &Component| match component {
            Component::Button(button) => button.label.clone().unwrap(),
            _ => panic!("un bouton"),
        };
        let mut targets = vec![station(), station(), station()];
        for (t, slug) in targets.iter_mut().zip(["shop_alpha", "shop_beta", "shop_gamma"]) {
            t.slug = format!("buildings/{slug}");
        }
        targets[2].district = Some("Sunny Beach".into());
        crate::modules::wiki::homonyms::qualify(&mut targets);
        let refs: Vec<&Target> = targets.iter().collect();
        let buttons = wiki_buttons(&refs);
        assert_eq!(buttons.len(), WIKI_LINKS_MAX);
        assert_eq!(label(&buttons[0]), "Voir sur ROB RUN Wiki (n° 1 · Downtown)", "texte brut, jamais le chemin");
        assert_eq!(label(&buttons[1]), "Voir sur ROB RUN Wiki (n° 2 · Downtown)");
        let beach = wiki_buttons(&[&targets[0], &targets[2]]);
        assert_eq!(label(&beach[1]), "Voir sur ROB RUN Wiki (Sunny Beach)", "sans qualificatif : le quartier");
        assert_eq!(label(&wiki_buttons(&[&targets[0]])[0]), WIKI_BUTTON, "une seule cible : le texte simple");
        let mut long = station();
        long.qualifier = Some(Qualifier::Readable("y".repeat(200)));
        let long = wiki_buttons(&[&long, &targets[2]]);
        assert!(label(&long[0]).chars().count() <= 80, "limite Discord des boutons");
    }

    #[test]
    fn the_panel_lists_one_line_per_target_with_its_link_and_credits() {
        let targets = [vault(), station(), bank()];
        let embeds = summary(&targets);
        assert_eq!(embeds.len(), 2);
        for embed in &embeds {
            valid(embed);
            assert!(
                embed.footer.as_ref().unwrap().text.starts_with("Source : ROB RUN Wiki"),
                "crédits sur chaque embed"
            );
        }
        let total: usize = embeds.iter().map(twilight_validate::embed::chars).sum();
        assert!(total <= 6000, "{total}");
        let buildings = embeds[0].description.as_deref().unwrap();
        let bank_line = buildings.find("Test Bank").unwrap();
        assert!(bank_line < buildings.find("Test Station").unwrap(), "la perceuse d'abord");
        assert!(buildings.contains(
            "**[Test Bank](https://robrunwiki.com/en/buildings/test_bank/)** · Downtown — 🔩 **1 perceuse** · 🪛 **3 \
             mini-perceuses** · 💳 1 carte"
        ));
        assert!(buildings.contains("mini-perceuse = Mini Drill"), "noms d'origine rappelés");
        let heists = embeds[1].description.as_deref().unwrap();
        assert!(heists.contains("🔴 **[Test Vault](https://robrunwiki.com/en/robberies/test-vault/)** · Test Bank"));
        assert!(!buildings.contains("<@") && !heists.contains("@everyone"), "aucune mention");

        // Beaucoup de cibles aux noms longs : le panneau reste dans les limites.
        let mut many: Vec<Target> = (0..40)
            .map(|i| {
                let mut b = station();
                b.slug = format!("buildings/b{i}");
                b.name = format!("Very Long Building Name Number {i} {}", "y".repeat(40));
                b
            })
            .collect();
        many.extend((0..12).map(|i| Target {
            slug: format!("robberies/h{i}"),
            name: format!("Heist {i} {}", "z".repeat(60)),
            ..vault()
        }));
        let embeds = summary(&many);
        embeds.iter().for_each(valid);
        let total: usize = embeds.iter().map(twilight_validate::embed::chars).sum();
        assert!(total <= 6000, "{total}");
        assert!(embeds[0].description.as_deref().unwrap().contains("autre(s) : `/encyclopedie wiki`"));

        let empty = summary(&[]);
        assert_eq!(empty.len(), 1);
        assert!(empty[0].description.as_deref().unwrap().contains("Première lecture"));
        assert!(panel_components(&[]).is_empty());
    }

    /// Nombre annoncé par « … et N autre(s) », zéro sans coupe.
    fn announced(description: &str) -> usize {
        description.lines().find_map(|line| line.strip_prefix("… et ")?.split(' ').next()?.parse().ok()).unwrap_or(0)
    }

    /// Cibles du wiki aux chemins et noms réalistes : `buildings` bâtiments,
    /// `heists` braquages.
    fn wiki_like(buildings: usize, heists: usize) -> Vec<Target> {
        let mut targets: Vec<Target> = (0..heists)
            .map(|i| Target {
                slug: format!("robberies/heist-number-{i}"),
                url: format!("https://robrunwiki.com/en/robberies/heist-number-{i}/"),
                name: format!("Heist Number {i}"),
                ..vault()
            })
            .collect();
        targets.extend((0..buildings).map(|i| {
            let mut b = if i % 2 == 0 { station() } else { bank() };
            b.slug = format!("buildings/city_building_number_{i}_east");
            b.url = format!("https://robrunwiki.com/en/{}/", b.slug);
            b.name = format!("Building Number {i}");
            b
        }));
        targets
    }

    #[test]
    fn no_target_is_cut_from_the_panel_without_saying_so() {
        for (buildings, heists) in [(21, 7), (25, 3), (33, 7), (40, 12)] {
            let targets = wiki_like(buildings, heists);
            let embeds = summary(&targets);
            embeds.iter().for_each(valid);
            let total: usize = embeds.iter().map(twilight_validate::embed::chars).sum();
            assert!(total <= 6000, "{total}");
            for (embed, kind, count) in [(&embeds[0], Kind::Building, buildings), (&embeds[1], Kind::Heist, heists)] {
                let description = embed.description.as_deref().unwrap();
                let shown = targets.iter().filter(|t| t.kind == kind && description.contains(&t.url)).count();
                assert_eq!(shown + announced(description), count, "{buildings}+{heists} : {description}");
                if shown < count {
                    assert!(description.ends_with("autre(s) : `/encyclopedie wiki`"), "{description}");
                }
            }
        }
        // Production : 28 cibles, toutes montrées.
        let embeds = summary(&wiki_like(21, 7));
        assert_eq!(announced(embeds[0].description.as_deref().unwrap()), 0, "21 bâtiments tiennent");
        assert_eq!(announced(embeds[1].description.as_deref().unwrap()), 0);
    }

    #[test]
    fn homonyms_are_told_apart_in_the_panel_the_menu_the_sheet_and_the_encyclopedia() {
        let mut targets: Vec<Target> =
            ["city_mini_market_east", "city_mini_market_east_bridge", "city_mini_market_west"]
                .iter()
                .map(|slug| {
                    let mut store = station();
                    store.slug = format!("buildings/{slug}");
                    store.url = format!("https://robrunwiki.com/en/buildings/{slug}/");
                    store.name = "Convenience Store".into();
                    store
                })
                .collect();
        crate::modules::wiki::homonyms::qualify(&mut targets);
        let panel = summary(&targets);
        let lines = panel[0].description.as_deref().unwrap();
        for label in ["Convenience Store (Est)", "Convenience Store (Pont)", "Convenience Store (Ouest)"] {
            assert!(lines.contains(&format!("**[{label}](")), "{lines}");
        }
        let components = panel_components(&targets);
        let Component::ActionRow(row) = &components[0] else { panic!("une ligne") };
        let Component::SelectMenu(menu) = &row.components[0] else { panic!("un menu") };
        let mut labels: Vec<&str> = menu.options.as_ref().unwrap().iter().map(|o| o.label.as_str()).collect();
        labels.sort_unstable();
        assert_eq!(labels, ["Convenience Store (Est)", "Convenience Store (Ouest)", "Convenience Store (Pont)"]);
        assert_eq!(detail(&targets[1]).title.as_deref(), Some("🏢 Convenience Store (Pont)"));
        let refs: Vec<&Target> = targets.iter().collect();
        let note = encyclopedia_note(&refs).unwrap();
        assert!(
            note.contains("[Convenience Store (Est · Downtown)]")
                && note.contains("[Convenience Store (Pont · Downtown)]"),
            "{note}"
        );
    }

    /// Menus du panneau : (custom_id, placeholder, valeurs).
    fn menus(targets: &[Target]) -> Vec<(String, String, Vec<String>)> {
        panel_components(targets)
            .iter()
            .map(|component| {
                twilight_validate::component::component_v1(component).unwrap_or_else(|e| panic!("composant : {e}"));
                let Component::ActionRow(row) = component else { panic!("une ligne") };
                assert_eq!(row.components.len(), 1, "un menu par ligne");
                let Component::SelectMenu(menu) = &row.components[0] else { panic!("un menu") };
                let values = menu.options.as_ref().unwrap().iter().map(|o| o.value.clone()).collect();
                (menu.custom_id.clone(), menu.placeholder.clone().unwrap(), values)
            })
            .collect()
    }

    // Production : « 25 sur 28 », et les trois absents étaient des braquages
    // (Police Station, Rusty Burgers Café, Seasons Hotel).
    #[test]
    fn buildings_and_heists_each_have_their_own_menu() {
        let targets = wiki_like(21, 7);
        let both = menus(&targets);
        assert_eq!(both.len(), 2);
        assert_eq!((both[0].0.as_str(), both[0].1.as_str()), ("wiki:detail:buildings", "Détail d'un bâtiment"));
        assert_eq!(both[0].2.len(), 21, "tous les bâtiments");
        assert!(both[0].2.iter().all(|v| v.starts_with("buildings/")));
        assert_eq!(
            (both[1].0.as_str(), both[1].1.as_str()),
            ("wiki:detail:heists", "Détail d'un braquage ou événement")
        );
        assert_eq!(both[1].2.len(), 7, "tous les braquages et événements");
        assert!(both[1].2.iter().all(|v| v.starts_with("robberies/")));

        let many = menus(&wiki_like(40, 12));
        assert_eq!(many[0].2.len(), 25);
        assert_eq!(many[0].1, "Détail d'un bâtiment (25 sur 40, les autres : /encyclopedie wiki)");
        assert_eq!((many[1].1.as_str(), many[1].2.len()), ("Détail d'un braquage ou événement", 12));
        let heists = menus(&wiki_like(0, 30));
        assert_eq!(heists.len(), 1, "sans bâtiment : un seul menu");
        assert_eq!(heists[0].1, "Détail d'un braquage ou événement (25 sur 30, les autres : /encyclopedie wiki)");
        assert!(heists.iter().chain(&many).all(|(_, placeholder, _)| placeholder.chars().count() <= 150));
    }

    // Production : « city\_mini\_market\_east » affiché avec ses barres obliques.
    #[test]
    fn each_text_is_escaped_once_in_the_panel() {
        let mut targets = vec![station(), station()];
        for (t, slug) in targets.iter_mut().zip(["city_shop_alpha", "city_shop_beta"]) {
            t.slug = format!("buildings/{slug}");
        }
        let mut odd = station();
        odd.slug = "buildings/odd".into();
        odd.name = crate::modules::wiki::parse::neutralize("Joe_s *Bar*");
        targets.push(odd);
        crate::modules::wiki::homonyms::qualify(&mut targets);
        let panel = summary(&targets);
        let text = panel[0].description.as_deref().unwrap();
        assert!(text.contains("**[Test Station (n° 1)]("), "le numéro, pas le chemin : {text}");
        assert!(text.contains("**[Joe s Bar]("), "nom du wiki inerte dans le lien : {text}");
        assert!(!text.contains('\\'), "aucune barre oblique dans les liens : {text}");
        // Fiche et encart : le numéro, plus le nom de la page (hors du lien).
        assert_eq!(detail(&targets[0]).title.as_deref(), Some("🏢 Test Station (n° 1 · `city_shop_alpha`)"));
        let note = encyclopedia_note(&[&targets[0], &targets[1]]).unwrap();
        assert!(
            note.contains("[Test Station (n° 1 · Downtown)](<https://robrunwiki.com/en/buildings/test_station/>) · `city_shop_alpha` : "),
            "{note}"
        );
        let labels: Vec<String> = panel_components(&targets)
            .iter()
            .flat_map(|c| match c {
                Component::ActionRow(row) => row.components.clone(),
                _ => Vec::new(),
            })
            .flat_map(|c| match c {
                Component::SelectMenu(menu) => menu.options.unwrap_or_default(),
                _ => Vec::new(),
            })
            .map(|o| o.label)
            .collect();
        assert!(labels.contains(&"Joe_s *Bar*".to_owned()), "menu : texte brut {labels:?}");
        assert!(labels.contains(&"Test Station (n° 1)".to_owned()), "menu : un numéro, pas le chemin {labels:?}");
    }

    #[test]
    fn the_building_menu_puts_drills_first_and_says_when_it_is_cut() {
        let mut targets = vec![station(), bank()];
        targets
            .extend((0..30).map(|i| target(&format!("buildings/b{i}"), Kind::Building, &format!("B{i}"), Vec::new())));
        targets.insert(0, vault());
        let components = panel_components(&targets);
        let Component::ActionRow(row) = &components[0] else { panic!("une ligne") };
        let Component::SelectMenu(menu) = &row.components[0] else { panic!("un menu") };
        let options = menu.options.as_ref().unwrap();
        assert_eq!(options.len(), 25);
        assert_eq!(options[0].value, "buildings/test_bank", "la perceuse d'abord");
        assert_eq!(options[0].description.as_deref(), Some("Downtown · 1 perceuse · 3 mini-perceuses"));
        assert_eq!(menu.custom_id, "wiki:detail:buildings");
        assert_eq!(
            menu.placeholder.as_deref(),
            Some("Détail d'un bâtiment (25 sur 32, les autres : /encyclopedie wiki)"),
            "coupe dite"
        );
        let Component::ActionRow(row) = &components[1] else { panic!("une ligne") };
        let Component::SelectMenu(menu) = &row.components[0] else { panic!("un menu") };
        assert_eq!(menu.options.as_ref().unwrap()[0].value, "robberies/test-vault");
        assert_eq!(menu.custom_id, "wiki:detail:heists");
    }

    #[test]
    fn the_encyclopedia_shows_the_wiki_next_to_the_staff_sheet_with_credits() {
        assert_eq!(encyclopedia_note(&[]), None);
        let bank = bank();
        let note = encyclopedia_note(&[&bank]).unwrap();
        let lines: Vec<&str> = note.lines().collect();
        assert_eq!(lines[0], "### 📖 Selon ROB RUN Wiki");
        assert!(
            lines[1]
                .starts_with("-# Source : ROB RUN Wiki · données de la version du jeu 0.7.0 vérifiées le 13/11/2026"),
            "crédits juste sous le titre : {note}"
        );
        assert!(
            lines[2].starts_with("[Test Bank](<https://robrunwiki.com/en/buildings/test_bank/>) : 🔩 **1 perceuse**")
        );
        let (a, mut b) = (station(), station());
        b.district = Some("Sunny Beach".into());
        let two = encyclopedia_note(&[&a, &b]).unwrap();
        assert!(two.contains("Test Station (Downtown)") && two.contains("Test Station (Sunny Beach)"), "{two}");
        let many: Vec<Target> = (0..5).map(|_| station()).collect();
        let refs: Vec<&Target> = many.iter().collect();
        let capped = encyclopedia_note(&refs).unwrap();
        assert_eq!(capped.lines().filter(|l| l.starts_with("[Test Station")).count(), WIKI_LINKS_MAX);
        assert!(capped.ends_with("… et 3 autre(s) : `/encyclopedie wiki`"), "{capped}");
    }
}
