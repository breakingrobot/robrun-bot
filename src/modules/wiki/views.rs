//! Rendu du wiki en Components V2, en français : fiche d'une cible (matériel,
//! portes), encart de l'encyclopédie, menus du panneau ; le panneau lui-même
//! est dans [`super::board`]. Chaque rendu porte les crédits exigés par le
//! wiki : « ROB RUN Wiki », lien actif vers la page source, version du jeu,
//! date de vérification, et la mention de ce que le bot a changé (traduit,
//! reformaté et totalisé). Les textes du wiki arrivent déjà neutralisés
//! (Markdown, mentions, liens nus : `parse::text`) : ils ne sont pas
//! réchappés ici. Un nom placé dans un lien masqué est rendu inerte sans
//! barre oblique (`Target::link_label`, `parse::link_text`).

use super::{Kind, Target, Tool, comparable, item_label, need_label, parse, phrase, plain};
use crate::{
    discord::{
        components::{container, row, select_option, separator, string_select, text_display, text_displays},
        site,
    },
    util::{
        format::{V2_TEXT_LIMIT, len16, truncate},
        ids::encode_custom_id,
    },
};
use twilight_model::channel::message::{Component, component::SelectMenuOption};

pub const NAMESPACE: &str = "wiki";
/// Couleur des bâtiments et des fiches.
pub const COLOR: u32 = 0xc0_39_2b;
/// Couleur des braquages et événements.
pub const HEIST_COLOR: u32 = 0xe6_7e_22;
/// Portes détaillées au plus sur une fiche.
const DOORS_SHOWN: usize = 10;
/// Une porte décrite en 600 octets au plus.
const DOOR_MAX: usize = 600;
/// Options d'un menu déroulant.
const MENU_MAX: usize = 25;
/// Texte du bouton vers la page source.
pub const WIKI_BUTTON: &str = "Voir sur ROB RUN Wiki";
/// Cibles du wiki citées au plus sous une fiche de l'encyclopédie (blocs et boutons).
pub const WIKI_LINKS_MAX: usize = 2;
/// Ligne d'un bloc qui garde la clé USB et les portes avec le matériel
/// (caractères UTF-16) ; au-delà, elles passent dessous, en petit.
const KIT_LINE_MAX: usize = 48;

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

/// Crédits avec un lien actif sur « ROB RUN Wiki » (`<…>` : sans aperçu).
pub fn linked_credits(url: &str, version: Option<&str>, checked: &[&str], from_heists: bool) -> String {
    credits(version, checked, from_heists).replacen("ROB RUN Wiki", &format!("[ROB RUN Wiki](<{url}>)"), 1)
}

/// Crédits d'une seule page, liés à elle.
fn target_credits(target: &Target) -> String {
    let checked: Vec<&str> = target.checked_on.as_deref().into_iter().collect();
    linked_credits(&target.url, target.game_version.as_deref(), &checked, target.version_from_heists)
}

/// Texte coupé à `max` octets au plus, sur un caractère entier, « … » compris.
pub fn cut(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    let mut end = max.saturating_sub('…'.len_utf8());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

/// Bouton lien vers la page source.
pub fn wiki_button(url: &str) -> Component {
    site::link_button(url.to_owned(), WIKI_BUTTON)
}

/// « 3 mini-perceuses ».
fn counted(count: u32, one: &str, many: &str) -> String {
    format!("{count} {}", if count > 1 { many } else { one })
}

/// Matériel d'un bloc du panneau ou de l'encart : la ligne principale, en
/// icônes (perceuses en gras : « 🔩 **1** 🪛 **3** 🔑 2 » ; chaque nombre
/// suit son icône, sans autre séparateur), et le secondaire (points de clé
/// USB, portes : « 💾 2 🚪 2 »). Rien à apporter : pas de ligne principale.
pub fn kit_block(target: &Target) -> (Option<String>, Option<String>) {
    let kit = target.kit();
    let mut main = Vec::new();
    for (tools, emoji, bold) in [
        (&[Tool::Drill][..], Tool::Drill.emoji(), true),
        (&[Tool::MiniDrill][..], Tool::MiniDrill.emoji(), true),
        (&[Tool::RoomKey, Tool::SafeKey][..], Tool::RoomKey.emoji(), false),
        (&[Tool::IdCard, Tool::Keycard][..], Tool::IdCard.emoji(), false),
        (&[Tool::GlassCutter, Tool::Jammer, Tool::Other][..], Tool::Other.emoji(), false),
    ] {
        match kit.count(tools) {
            0 => {}
            n if bold => main.push(format!("{emoji} **{n}**")),
            n => main.push(format!("{emoji} {n}")),
        }
    }
    let mut small = Vec::new();
    let usb = match (kit.usb_points, kit.usb_unspecified) {
        (0, false) => None,
        (0, true) => Some("points non précisés".to_owned()),
        (points, false) => Some(points.to_string()),
        (points, true) => Some(format!("{points} + non précisés")),
    };
    if let Some(usb) = usb {
        small.push(format!("{} {usb}", Tool::Usb.emoji()));
    }
    if !target.doors.is_empty() {
        small.push(format!("🚪 {}", target.doors.len()));
    }
    ((!main.is_empty()).then(|| main.join(" ")), (!small.is_empty()).then(|| small.join(" ")))
}

/// Légende des icônes montrées par `targets`, puis les noms anglais du jeu
/// en petit (« carte = ID Card, Keycard »).
pub fn legend(targets: &[Target]) -> String {
    let kits: Vec<super::Kit> = targets.iter().map(Target::kit).collect();
    let any = |tools: &[Tool]| kits.iter().any(|kit| kit.count(tools) > 0);
    let entries = [
        (any(&[Tool::Drill]), "🔩 perceuse", Some("perceuse = Drill")),
        (any(&[Tool::MiniDrill]), "🪛 mini-perceuse", Some("mini-perceuse = Mini Drill")),
        (any(&[Tool::RoomKey, Tool::SafeKey]), "🔑 clé", Some("clé = Room Key, Safe Key")),
        (any(&[Tool::IdCard, Tool::Keycard]), "🪪 carte", Some("carte = ID Card, Keycard")),
        (
            kits.iter().any(|kit| kit.usb_points > 0 || kit.usb_unspecified),
            "💾 clé USB (points)",
            Some("clé USB = USB Hacking Tool"),
        ),
        (any(&[Tool::GlassCutter, Tool::Jammer, Tool::Other]), "🧰 autre objet", None),
        (targets.iter().any(|t| !t.needs.is_empty()), "🎒 pour commencer", None),
        (targets.iter().any(|t| !t.doors.is_empty()), "🚪 portes", None),
    ];
    let shown: Vec<_> = entries.iter().filter(|(present, ..)| *present).collect();
    if shown.is_empty() {
        return String::new();
    }
    let icons: Vec<&str> = shown.iter().map(|(_, icon, _)| *icon).collect();
    let mut text = format!("-# {}", icons.join(" · "));
    let english: Vec<&str> = shown.iter().filter_map(|(.., english)| *english).collect();
    if !english.is_empty() {
        text.push_str(&format!("\n-# {}", english.join(" · ")));
    }
    text
}

/// Nom gras, lié à sa page : texte inerte sans barre oblique (Discord
/// affiche les échappements dans un lien masqué).
pub fn linked(target: &Target) -> String {
    format!("**[{}]({})**", target.link_label(), target.url)
}

/// Nom de la page d'une cible que seul un numéro distingue, à part : un
/// lien masqué n'a pas de code (« · `shop_alpha` »).
fn page_suffix(target: &Target) -> String {
    target.page().map(|page| format!(" · `{page}`")).unwrap_or_default()
}

/// Bloc d'une cible : nom lié, puis matériel ; un braquage dit aussi son
/// statut, ce qu'il faut pour commencer et son lieu.
pub fn target_block(target: &Target, name: &str) -> String {
    let mut lines = Vec::new();
    match target.status {
        Some(status) => lines.push(format!("{} {name}", status.emoji())),
        None => lines.push(name.to_owned()),
    }
    if let Some(needs) = needs_line(target) {
        lines.push(format!("🎒 {needs}"));
    }
    // Le lieu d'un braquage, s'il ne porte pas déjà son nom.
    let location = target
        .location
        .as_ref()
        .filter(|l| target.kind == Kind::Heist && comparable(l) != comparable(&target.name))
        .map(|location| format!("📍 {location}"));
    let (main, small) = kit_block(target);
    let mut small: Vec<String> = small.into_iter().collect();
    match (lines.last_mut().filter(|_| !target.needs.is_empty()), location) {
        // « 🎒 Drill · 📍 Harbor » : le lieu rejoint ce qu'il faut pour commencer.
        (Some(needs), Some(location)) => needs.push_str(&format!(" · {location}")),
        (_, Some(location)) => small.insert(0, location),
        _ => {}
    }
    if target.kind == Kind::Building && target.doors.is_empty() {
        small.push("rien à apporter".to_owned());
    }
    let small = (!small.is_empty()).then(|| small.join(" · "));
    match (main, small) {
        // Ligne courte : le secondaire la rejoint, sinon il passe dessous en petit.
        (Some(main), Some(small)) if len16(&main) + 1 + len16(&small) <= KIT_LINE_MAX => {
            lines.push(format!("{main} {small}"))
        }
        (Some(main), small) => {
            lines.push(main);
            lines.extend(small.map(|small| format!("-# {small}")));
        }
        (None, Some(small)) => lines.push(format!("-# {small}")),
        (None, None) => {}
    }
    lines.join("\n")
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

/// Une porte : l'outil ou la clé, ce qu'elle ouvre, ce qu'elle cache, ce
/// qu'il faut apporter ; le butin en petit.
fn door_block(door: &super::Door) -> String {
    let mut lines = vec![match &door.opens {
        Some(opens) => format!("**🔓 {}** · ouvre {}", item_label(&door.opener), phrase(opens, 1)),
        None => format!("**🔓 {}**", item_label(&door.opener)),
    }];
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
        lines.push(format!("-# Butin : {}", door.inside.join(", ")));
    }
    cut(&lines.join("\n"), DOOR_MAX)
}

/// Fiche complète d'une cible : titre lié à la page, « À apporter »
/// (perceuses d'abord), « Portes », crédits et bouton vers la page.
pub fn detail(target: &Target) -> Vec<Component> {
    let emoji = match target.kind {
        Kind::Heist => "💰",
        Kind::Building => "🏢",
    };
    let mut head = vec![format!("## {emoji} [{}]({}){}", target.link_label(), target.url, page_suffix(target))];
    let mut meta: Vec<String> = category(target).into_iter().collect();
    meta.extend(place(target).map(|place| format!("📍 {place}")));
    if !meta.is_empty() {
        head.push(format!("-# {}", meta.join(" · ")));
    }
    if let Some(status) = target.status {
        head.push(format!("{} {}", status.emoji(), status.label()));
    }
    if let Some(needs) = needs_line(target) {
        head.push(format!("🎒 Pour commencer : **{needs}**"));
    }
    let head = cut(&head.join("\n"), 1200);
    let kit = kit_lines(target);
    let kit = if kit.is_empty() {
        "### 🛠️ À apporter\nAucune porte verrouillée indiquée par le wiki.".to_owned()
    } else {
        let lines: Vec<String> = kit.iter().map(|line| format!("- {line}")).collect();
        cut(&format!("### 🛠️ À apporter\n{}", lines.join("\n")), 1000)
    };
    let credits = format!("-# {}", target_credits(target));
    // Les portes se partagent ce qui reste des 4000 caractères UTF-16 (les
    // sauts entre deux textes ne comptent pas), l'annonce de la suite gardée.
    let more = |n: usize| format!("-# … et {n} autre(s) porte(s) sur la page du wiki.");
    let title = "### 🚪 Portes";
    let reserve = len16(&more(target.doors.len())) + 1;
    let mut left = V2_TEXT_LIMIT.saturating_sub(len16(&head) + len16(&kit) + len16(&credits) + len16(title));
    let mut doors = vec![title.to_owned()];
    let mut shown = 0;
    for (index, door) in target.doors.iter().take(DOORS_SHOWN).enumerate() {
        let block = door_block(door);
        let last = index + 1 == target.doors.len();
        if len16(&block) + 1 + if last { 0 } else { reserve } > left {
            break;
        }
        left -= len16(&block) + 1;
        doors.push(block);
        shown += 1;
    }
    if target.doors.len() > shown {
        doors.push(more(target.doors.len() - shown));
    }
    let mut inner = text_displays(&head);
    inner.push(separator());
    inner.extend(text_displays(&kit));
    if !target.doors.is_empty() {
        inner.push(separator());
        inner.extend(text_displays(&doors.join("\n")));
    }
    inner.push(separator());
    inner.push(text_display(credits));
    inner.push(row(vec![wiki_button(&target.url)]));
    vec![container(Some(COLOR), inner)]
}

/// Ordre du panneau et du menu : perceuses, puis mini-perceuses, puis nom.
pub(super) fn by_drills(a: &&Target, b: &&Target) -> std::cmp::Ordering {
    let key = |t: &Target| {
        let kit = t.kit();
        (std::cmp::Reverse(kit.count(&[Tool::Drill])), std::cmp::Reverse(kit.count(&[Tool::MiniDrill])))
    };
    key(a).cmp(&key(b)).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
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

/// Texte de l'encart « Selon ROB RUN Wiki » sous une fiche de braquage de
/// l'encyclopédie : le matériel du wiki, à côté de la fiche du staff (qui
/// n'est jamais modifiée). Crédits juste sous le titre, puis un bloc par
/// cible comme sur le panneau, [`WIKI_LINKS_MAX`] au plus.
pub fn encyclopedia_note(targets: &[&Target]) -> Option<String> {
    let first = targets.first()?;
    let dates: Vec<&str> = targets.iter().filter_map(|t| t.checked_on.as_deref()).collect();
    let source = targets.iter().find(|t| t.game_version.is_some());
    let version = source.and_then(|t| t.game_version.as_deref());
    let from_heists = source.is_some_and(|t| t.version_from_heists);
    let mut blocks =
        vec![format!("### 📖 Selon ROB RUN Wiki\n-# {}", linked_credits(&first.url, version, &dates, from_heists))];
    let several = targets.len() > 1;
    for target in targets.iter().take(WIKI_LINKS_MAX) {
        let name = match tag(target).filter(|_| several) {
            Some(tag) => {
                let text = parse::link_text(&format!("{} ({tag})", plain(&target.name)));
                format!("**[{text}]({})**", target.url)
            }
            None => linked(target),
        };
        blocks.push(target_block(target, &format!("{name}{}", page_suffix(target))));
    }
    if targets.len() > WIKI_LINKS_MAX {
        blocks.push(format!("-# … et {} autre(s) : `/encyclopedie wiki`", targets.len() - WIKI_LINKS_MAX));
    }
    Some(blocks.join("\n"))
}

/// Fiche de braquage de l'encyclopédie suivie de l'encart « Selon ROB RUN
/// Wiki », au même aspect que la fiche du wiki : un encadré avec le texte et
/// un bouton par page citée ; `buttons` (« Lancer en op », site) dessous.
/// `None` si le wiki ne décrit pas ce lieu. La fiche du staff cède la place
/// à l'encart : ses crédits ne sont jamais tronqués.
pub fn encyclopedia_message(staff: &str, targets: &[&Target], buttons: Vec<Component>) -> Option<Vec<Component>> {
    let note = encyclopedia_note(targets)?;
    // `cut` compte en octets : un majorant des caractères UTF-16 de Discord.
    let staff = cut(staff, V2_TEXT_LIMIT.saturating_sub(len16(&note)));
    let mut inner = text_displays(&note);
    inner.push(row(wiki_buttons(targets)));
    let mut components = text_displays(&staff);
    components.push(container(Some(COLOR), inner));
    if !buttons.is_empty() {
        components.push(row(buttons));
    }
    Some(components)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        discord::components::{v2_len16, v2_text, v2_usage},
        modules::wiki::{
            Availability,
            homonyms::Qualifier,
            tests::{door, target},
        },
        util::format::V2_COMPONENT_LIMIT,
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

    /// Composants valides et dans les limites V2 ; rend leur texte.
    fn checked(components: &[Component]) -> String {
        for component in components {
            twilight_validate::component::component_v2(component).unwrap_or_else(|e| panic!("composant : {e}"));
        }
        let (_, count) = v2_usage(components);
        let text = v2_len16(components);
        assert!(text <= V2_TEXT_LIMIT && count <= V2_COMPONENT_LIMIT, "{text} caractères, {count} composants");
        v2_text(components)
    }

    /// Boutons d'un message V2, imbriqués compris : (libellé, adresse).
    fn buttons(components: &[Component]) -> Vec<(String, String)> {
        components
            .iter()
            .flat_map(|component| match component {
                Component::Container(container) => buttons(&container.components),
                Component::ActionRow(row) => buttons(&row.components),
                Component::Button(button) => {
                    vec![(button.label.clone().unwrap_or_default(), button.url.clone().unwrap_or_default())]
                }
                _ => Vec::new(),
            })
            .collect()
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
        assert!(
            linked_credits("https://robrunwiki.com/en/robberies/", Some("0.7.0"), &[], false)
                .starts_with("Source : [ROB RUN Wiki](<https://robrunwiki.com/en/robberies/>) · données")
        );
        let mut bank = bank();
        bank.version_from_heists = true;
        assert!(checked(&detail(&bank)).contains("(indiquée sur les pages des braquages)"));
    }

    #[test]
    fn a_card_links_its_page_lists_what_to_bring_drills_first_then_the_doors() {
        let card = detail(&bank());
        let text = checked(&card);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "## 🏢 [Test Bank](https://robrunwiki.com/en/buildings/test_bank/)", "titre lié");
        assert_eq!(lines[1], "-# Grand commerce · 📍 Downtown");
        let bring = text.find("### 🛠️ À apporter").unwrap();
        assert_eq!(
            &text[bring..].lines().skip(1).take(3).collect::<Vec<_>>(),
            &[
                "- 🔩 **1 × Perceuse (Drill)**",
                "- 🪛 **3 × Mini-perceuse (Mini Drill)**",
                "- 🪪 1 × Carte d'identité (ID Card Test Bank)"
            ]
        );
        let doors = text.find("### 🚪 Portes").unwrap();
        assert!(bring < doors);
        assert!(text[doors..].starts_with(
            "### 🚪 Portes\n**🔓 Perceuse (Drill)** · ouvre la salle forte\nDerrière : 3 grands coffres, 12 coffres de \
             dépôt\nÀ apporter : 3 × Mini-perceuse (Mini Drill)\n-# Butin : Gold Bar"
        ));
        let credits = lines.iter().find(|l| l.starts_with("-# Source")).unwrap();
        assert!(credits.starts_with("-# Source : [ROB RUN Wiki](<https://robrunwiki.com/en/buildings/test_bank/>)"));
        assert!(credits.contains("0.7.0") && credits.ends_with("traduites, reformatées et totalisées par le bot"));
        assert_eq!(
            buttons(&card),
            [(WIKI_BUTTON.to_owned(), "https://robrunwiki.com/en/buildings/test_bank/".to_owned())]
        );
    }

    #[test]
    fn the_usb_key_is_counted_in_points() {
        let text = checked(&detail(&station()));
        assert!(text.contains("- 💾 Clé USB de piratage (USB Hacking Tool) : 2 point(s)"));
        assert!(text.contains("À apporter : Clé USB de piratage (USB Hacking Tool) (2 point(s) par ordinateur)"));
        assert_eq!(kit_block(&station()), (Some("🪛 **1** 🔑 2".to_owned()), Some("💾 2 🚪 2".to_owned())));
    }

    #[test]
    fn a_usb_key_without_points_is_shown_not_dropped() {
        let mut station = station();
        station.doors[0].bring[1].points_per = None;
        let text = checked(&detail(&station));
        assert!(text.contains("- 💾 Clé USB de piratage (USB Hacking Tool) : points non précisés"));
        assert!(text.contains("À apporter : Clé USB de piratage (USB Hacking Tool) (points non précisés)"));
        assert_eq!(kit_block(&station).1.as_deref(), Some("💾 points non précisés 🚪 2"));
    }

    #[test]
    fn escaped_wiki_text_stays_inert_in_links_and_plain_in_menus() {
        let mut evil = station();
        evil.name = crate::modules::wiki::parse::neutralize("[x](https://evil) @everyone");
        let block = target_block(&evil, &linked(&evil));
        // Texte de lien masqué : inerte sans barre oblique (Discord les y affiche).
        assert!(
            block.starts_with(
                "**[x(https:\u{200b}//evil) @\u{200b}everyone](https://robrunwiki.com/en/buildings/test_station/)**"
            ),
            "{block}"
        );
        assert!(!block.contains('\\'), "{block}");
        // Fiche : titre lié au libellé numéroté, le nom de la page à part.
        let mut shops = vec![station(), station()];
        for (t, slug) in shops.iter_mut().zip(["shop_alpha", "shop_beta"]) {
            t.slug = format!("buildings/{slug}");
        }
        crate::modules::wiki::homonyms::qualify(&mut shops);
        let card = checked(&detail(&shops[0]));
        assert!(
            card.starts_with(
                "## 🏢 [Test Station (n° 1)](https://robrunwiki.com/en/buildings/test_station/) · `shop_alpha`"
            ),
            "{card}"
        );
        let components = panel_components(&[evil]);
        let Component::ActionRow(row) = &components[0] else { panic!("une ligne") };
        let Component::SelectMenu(menu) = &row.components[0] else { panic!("un menu") };
        assert_eq!(menu.options.as_ref().unwrap()[0].label, "[x](https://evil) @everyone", "menu : texte brut");
    }

    #[test]
    fn a_heist_card_says_what_starts_it_and_its_status() {
        let text = checked(&detail(&vault()));
        assert!(text.contains("🔴 Indisponible"), "{text}");
        assert!(text.contains("🎒 Pour commencer : **Drill, Jammer (impossible à obtenir)**"), "{text}");
        assert!(text.contains("📍 Test Bank · Downtown"), "{text}");
        assert!(text.contains("Aucune porte verrouillée indiquée par le wiki."));
        assert!(!text.contains("### 🚪 Portes"), "sans porte : pas de rubrique vide");
    }

    #[test]
    fn a_huge_page_still_fits_in_one_card() {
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
        let text = checked(&detail(&big));
        assert!(text.contains("autre(s) porte(s) sur la page du wiki."), "coupe dite");
        let mut named = bank();
        named.name = "B".into();
        named.qualifier = Some(Qualifier::Readable("q".repeat(250)));
        named.doors = (0..10).map(|i| door(&format!("Room Key {i}"), &[(1, long.as_str())], &[])).collect();
        checked(&detail(&named));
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
    fn homonyms_are_told_apart_in_the_menu_the_card_and_the_encyclopedia() {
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
        let components = panel_components(&targets);
        let Component::ActionRow(row) = &components[0] else { panic!("une ligne") };
        let Component::SelectMenu(menu) = &row.components[0] else { panic!("un menu") };
        let mut labels: Vec<&str> = menu.options.as_ref().unwrap().iter().map(|o| o.label.as_str()).collect();
        labels.sort_unstable();
        assert_eq!(labels, ["Convenience Store (Est)", "Convenience Store (Ouest)", "Convenience Store (Pont)"]);
        let card = checked(&detail(&targets[1]));
        assert!(card.starts_with("## 🏢 [Convenience Store (Pont)]("), "{card}");
        let refs: Vec<&Target> = targets.iter().collect();
        let note = encyclopedia_note(&refs).unwrap();
        assert!(
            note.contains("**[Convenience Store (Est · Downtown)](")
                && note.contains("**[Convenience Store (Pont · Downtown)]("),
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
    fn the_encyclopedia_box_looks_like_the_card_with_credits_first() {
        assert_eq!(encyclopedia_note(&[]), None);
        assert!(encyclopedia_message("Fiche", &[], Vec::new()).is_none(), "le wiki ne décrit pas ce lieu");
        let bank = bank();
        let note = encyclopedia_note(&[&bank]).unwrap();
        let lines: Vec<&str> = note.lines().collect();
        assert_eq!(lines[0], "### 📖 Selon ROB RUN Wiki");
        assert!(
            lines[1].starts_with(
                "-# Source : [ROB RUN Wiki](<https://robrunwiki.com/en/buildings/test_bank/>) · données de la version \
                 du jeu 0.7.0 vérifiées le 13/11/2026"
            ),
            "crédits juste sous le titre : {note}"
        );
        assert_eq!(lines[2], "**[Test Bank](https://robrunwiki.com/en/buildings/test_bank/)**");
        assert_eq!(lines[3], "🔩 **1** 🪛 **3** 🪪 1 🚪 2", "même bloc que le panneau");
        let (a, mut b) = (station(), station());
        b.district = Some("Sunny Beach".into());
        let two = encyclopedia_note(&[&a, &b]).unwrap();
        assert!(two.contains("Test Station (Downtown)") && two.contains("Test Station (Sunny Beach)"), "{two}");
        let many: Vec<Target> = (0..5).map(|_| station()).collect();
        let refs: Vec<&Target> = many.iter().collect();
        let capped = encyclopedia_note(&refs).unwrap();
        assert_eq!(capped.lines().filter(|l| l.starts_with("**[Test Station")).count(), WIKI_LINKS_MAX);
        assert!(capped.ends_with("-# … et 3 autre(s) : `/encyclopedie wiki`"), "{capped}");

        // Fiche du staff très longue : elle cède la place, l'encart reste entier.
        let staff = format!("## 💰 Test Bank\n{}", "Butin du staff. ".repeat(400));
        let launch = Component::Button(crate::discord::components::button(
            "encyclopedie:op:1".into(),
            "Lancer en op",
            twilight_model::channel::message::component::ButtonStyle::Primary,
        ));
        let message = encyclopedia_message(&staff, &[&bank], vec![launch]).unwrap();
        let text = checked(&message);
        assert!(text.starts_with("## 💰 Test Bank") && text.contains("…\n### 📖 Selon ROB RUN Wiki"), "{text}");
        assert!(text.trim_end().ends_with("🔩 **1** 🪛 **3** 🪪 1 🚪 2"), "{text}");
        let labels: Vec<String> = buttons(&message).into_iter().map(|(label, _)| label).collect();
        assert_eq!(labels, [WIKI_BUTTON, "Lancer en op"]);
    }
}
