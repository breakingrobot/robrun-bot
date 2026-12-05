//! BBCode des annonces Steam → Markdown Discord.
//!
//! Steam rédige ses annonces en BBCode (`[h2]`, `[b]`, `[list][*]`, `[url=…]`,
//! `[img]`, `[p]`…). On garde le sens (titres, gras, listes, liens), on retire
//! ce que Discord ne montre pas dans un texte (images, vidéos intégrées) et la
//! première image devient l'illustration du message.

/// Annonce convertie.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Converted {
    pub markdown: String,
    /// Première image de l'annonce (adresse complète).
    pub image: Option<String>,
}

/// Préfixe des images hébergées par Steam dans le BBCode.
const CLAN_IMAGE: &str = "{STEAM_CLAN_IMAGE}";
const CLAN_IMAGE_URL: &str = "https://clan.akamai.steamstatic.com/images";
/// Longueur maximale d'une balise : au-delà, le crochet est du texte.
const TAG_MAX: usize = 300;
/// Balises ouvertes à la fois : au-delà, elles restent du texte (le rendu est
/// récursif, une imbrication sans fin ferait déborder la pile).
const MAX_DEPTH: usize = 32;

pub fn to_markdown(bbcode: &str) -> Converted {
    let nodes = tree(tokenize(bbcode));
    let mut image = None;
    let raw = render(&nodes, &mut image);
    Converted { markdown: tidy(&raw), image }
}

#[derive(Debug)]
enum Token {
    Text(String),
    /// `raw` : la balise telle qu'écrite, rendue en texte si elle reste inconnue et ouverte.
    Open {
        name: String,
        arg: String,
        raw: String,
    },
    Close(String),
}

/// Découpe en texte et balises ; un crochet qui n'ouvre pas une balise reste du texte.
fn tokenize(input: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut text = String::new();
    let mut rest = input;
    while let Some(start) = rest.find('[') {
        text.push_str(&rest[..start]);
        let tail = &rest[start + 1..];
        match tail.find(']').filter(|&end| end <= TAG_MAX).and_then(|end| tag(&tail[..end]).map(|t| (t, end))) {
            Some((token, end)) => {
                if !text.is_empty() {
                    tokens.push(Token::Text(std::mem::take(&mut text)));
                }
                rest = &tail[end + 1..];
                // `[noparse]` : tout jusqu'à sa fermeture est du texte, balises comprises.
                let verbatim = matches!(&token, Token::Open { name, .. } if name == "noparse");
                tokens.push(token);
                if verbatim {
                    let close = rest.find("[/noparse]").unwrap_or(rest.len());
                    if close > 0 {
                        tokens.push(Token::Text(rest[..close].to_owned()));
                    }
                    rest = &rest[close..];
                }
            }
            None => {
                text.push('[');
                rest = tail;
            }
        }
    }
    text.push_str(rest);
    if !text.is_empty() {
        tokens.push(Token::Text(text));
    }
    tokens
}

/// Contenu entre crochets → balise, si c'en est une.
fn tag(inner: &str) -> Option<Token> {
    if inner.contains(['[', '\n']) {
        return None;
    }
    let is_name = |name: &str| {
        name == "*"
            || name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.chars().all(|c| c.is_ascii_alphanumeric())
    };
    if let Some(name) = inner.strip_prefix('/') {
        let name = name.trim().to_ascii_lowercase();
        return is_name(&name).then_some(Token::Close(name));
    }
    let split = inner.find(['=', ' ']).unwrap_or(inner.len());
    let name = inner[..split].to_ascii_lowercase();
    is_name(&name).then(|| Token::Open { name, arg: inner[split..].trim().to_owned(), raw: format!("[{inner}]") })
}

#[derive(Debug)]
enum Node {
    Text(String),
    Elem { name: String, arg: String, children: Vec<Node> },
}

/// Balises sans fermeture.
fn is_void(name: &str) -> bool {
    matches!(name, "*" | "hr" | "br")
}

/// Balises que l'on sait rendre : jamais fermées, elles courent jusqu'à la fin du texte.
const KNOWN: &[&str] = &[
    "b",
    "i",
    "u",
    "s",
    "strike",
    "spoiler",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "p",
    "list",
    "ul",
    "olist",
    "ol",
    "quote",
    "code",
    "noparse",
    "img",
    "previewyoutube",
    "url",
    "table",
    "tr",
    "td",
    "th",
];

/// Balise ouverte pendant la construction de l'arbre.
struct Opened {
    name: String,
    arg: String,
    raw: String,
    children: Vec<Node>,
}

/// Arbre des balises ; une fermeture orpheline est ignorée, une balise inconnue jamais fermée redevient du texte.
fn tree(tokens: Vec<Token>) -> Vec<Node> {
    let root = Opened { name: String::new(), arg: String::new(), raw: String::new(), children: Vec::new() };
    let mut stack = vec![root];
    fn close_top(stack: &mut Vec<Opened>, closed: bool) {
        let Some(top) = stack.pop() else { return };
        let Some(parent) = stack.last_mut() else { return };
        if closed || KNOWN.contains(&top.name.as_str()) {
            parent.children.push(Node::Elem { name: top.name, arg: top.arg, children: top.children });
        } else {
            parent.children.push(Node::Text(top.raw));
            parent.children.extend(top.children);
        }
    }
    for token in tokens {
        match token {
            Token::Text(text) => stack.last_mut().expect("racine").children.push(Node::Text(text)),
            Token::Open { name, arg, .. } if is_void(&name) => {
                stack.last_mut().expect("racine").children.push(Node::Elem { name, arg, children: Vec::new() });
            }
            Token::Open { raw, .. } if stack.len() > MAX_DEPTH => {
                stack.last_mut().expect("racine").children.push(Node::Text(raw));
            }
            Token::Open { name, arg, raw } => stack.push(Opened { name, arg, raw, children: Vec::new() }),
            Token::Close(name) => {
                if let Some(depth) = stack.iter().skip(1).rposition(|open| open.name == name) {
                    // Les balises ouvertes au-dessus se ferment avec elle.
                    while stack.len() > depth + 2 {
                        close_top(&mut stack, false);
                    }
                    close_top(&mut stack, true);
                }
            }
        }
    }
    while stack.len() > 1 {
        close_top(&mut stack, false);
    }
    stack.pop().map(|root| root.children).unwrap_or_default()
}

/// Argument d'une balise : `=valeur`, `="valeur"` ou `attribut="valeur"`.
fn arg_value(arg: &str, attribute: &str) -> String {
    let arg = arg.trim();
    let value = match arg.strip_prefix('=') {
        Some(value) => value,
        None => arg
            .find(&format!("{attribute}="))
            .map(|at| &arg[at + attribute.len() + 1..])
            .map(|v| v.split_whitespace().next().unwrap_or_default())
            .unwrap_or_default(),
    };
    value.trim().trim_matches(['"', '\'']).trim().to_owned()
}

fn image_url(raw: &str) -> String {
    raw.trim().replace(CLAN_IMAGE, CLAN_IMAGE_URL)
}

fn decode_entities(text: &str) -> String {
    text.replace("&nbsp;", " ")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Texte brut (sans balise) de nœuds : adresse d'une image ou d'un lien.
fn plain(nodes: &[Node]) -> String {
    nodes
        .iter()
        .map(|node| match node {
            Node::Text(text) => decode_entities(text),
            Node::Elem { children, .. } => plain(children),
        })
        .collect()
}

/// Entoure de marqueurs le texte, hors espaces de bord (`** x**` ne s'afficherait pas en gras).
fn wrap(inner: &str, marker: &str) -> String {
    let trimmed = inner.trim();
    if trimmed.is_empty() {
        return inner.to_owned();
    }
    let start = inner.len() - inner.trim_start().len();
    let end = inner.trim_end().len();
    format!("{}{marker}{trimmed}{marker}{}", &inner[..start], &inner[end..])
}

/// Préfixe chaque ligne (citations, éléments de liste imbriqués).
fn indent(text: &str, first: &str, others: &str) -> String {
    text.lines()
        .enumerate()
        .map(|(i, line)| format!("{}{line}", if i == 0 { first } else { others }))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Une liste : ses éléments commencent à chaque `[*]`.
fn render_list(children: &[Node], ordered: bool, image: &mut Option<String>) -> String {
    let mut items: Vec<Vec<&Node>> = Vec::new();
    for child in children {
        match child {
            Node::Elem { name, .. } if name == "*" => items.push(Vec::new()),
            other => match items.last_mut() {
                Some(item) => item.push(other),
                // Texte avant le premier `[*]` (souvent un retour à la ligne) : ignoré s'il est vide.
                None if matches!(other, Node::Text(t) if t.trim().is_empty()) => {}
                None => items.push(vec![other]),
            },
        }
    }
    let mut kept = 0;
    let lines: Vec<String> = items
        .iter()
        .filter_map(|item| {
            let text: String = item.iter().map(|node| render_node(node, image)).collect();
            // Un élément tient en lignes serrées : pas de ligne vide avant une sous-liste.
            let text = tidy(&text).lines().filter(|line| !line.trim().is_empty()).collect::<Vec<_>>().join("\n");
            if text.is_empty() {
                return None;
            }
            kept += 1;
            let bullet = if ordered { format!("{kept}. ") } else { "- ".to_owned() };
            let others = " ".repeat(bullet.len());
            Some(indent(&text, &bullet, &others))
        })
        .collect();
    format!("\n{}\n", lines.join("\n"))
}

fn render(nodes: &[Node], image: &mut Option<String>) -> String {
    nodes.iter().map(|node| render_node(node, image)).collect()
}

fn render_node(node: &Node, image: &mut Option<String>) -> String {
    let (name, arg, children) = match node {
        Node::Text(text) => return decode_entities(text),
        Node::Elem { name, arg, children } => (name, arg, children),
    };
    let inner = || {
        let mut ignored = None;
        render(children, &mut ignored)
    };
    let inline = |text: String| text.split_whitespace().collect::<Vec<_>>().join(" ");
    match name.as_str() {
        "b" => wrap(&render(children, image), "**"),
        "i" => wrap(&render(children, image), "*"),
        "u" => wrap(&render(children, image), "__"),
        "strike" | "s" => wrap(&render(children, image), "~~"),
        "spoiler" => wrap(&render(children, image), "||"),
        "h1" => format!("\n# {}\n", inline(render(children, image))),
        "h2" => format!("\n## {}\n", inline(render(children, image))),
        "h3" | "h4" | "h5" => format!("\n### {}\n", inline(render(children, image))),
        "p" => format!("\n{}\n", render(children, image)),
        "br" => "\n".to_owned(),
        "hr" => "\n──────────\n".to_owned(),
        "*" => "\n- ".to_owned(),
        "list" | "ul" => render_list(children, false, image),
        "olist" | "ol" => render_list(children, true, image),
        "quote" => format!("\n{}\n", indent(tidy(&render(children, image)).as_str(), "> ", "> ")),
        "code" => format!("\n```\n{}\n```\n", plain(children).trim_matches('\n')),
        "noparse" => plain(children),
        "img" => {
            let src = arg_value(arg, "src");
            let url = image_url(&if src.is_empty() { plain(children) } else { src });
            if image.is_none() && url.starts_with("https://") {
                *image = Some(url);
            }
            String::new()
        }
        "previewyoutube" => {
            let id = arg_value(arg, "id");
            let id = id.split(';').next().unwrap_or_default();
            if id.is_empty() { String::new() } else { format!("\nhttps://youtu.be/{id}\n") }
        }
        "url" => {
            let href = arg_value(arg, "href");
            let label = inline(render(children, image));
            match (href.is_empty(), label.is_empty()) {
                (true, _) => plain(children).trim().to_owned(),
                (false, true) => href,
                (false, false) if label == href => href,
                (false, false) => format!("[{}]({href})", label.replace(['[', ']'], "")),
            }
        }
        "tr" => format!("\n{}", inner().trim()),
        "td" | "th" => format!("{} | ", inline(inner())).replace(" |  | ", " | "),
        _ => render(children, image),
    }
}

/// Espaces de fin de ligne retirés, trois retours à la ligne ou plus ramenés à deux.
fn tidy(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank = 0;
    for line in text.trim().lines() {
        let line = line.trim_end();
        if line.is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn md(bbcode: &str) -> String {
        to_markdown(bbcode).markdown
    }

    #[test]
    fn inline_styles_become_discord_markdown() {
        assert_eq!(
            md("[b]Gras[/b], [i]italique[/i], [u]souligné[/u], [strike]barré[/strike], [spoiler]secret[/spoiler]"),
            "**Gras**, *italique*, __souligné__, ~~barré~~, ||secret||"
        );
    }

    #[test]
    fn headings_paragraphs_and_rules_keep_their_shape() {
        assert_eq!(
            md("[h1]Mise à jour 0.3[/h1][p]Bonjour à tous ![/p][p][/p][p]Merci.[/p][hr][/hr][h3]Suite[/h3]"),
            "# Mise à jour 0.3\n\nBonjour à tous !\n\nMerci.\n\n──────────\n\n### Suite"
        );
    }

    #[test]
    fn lists_become_bullets_or_numbers_even_nested() {
        let bbcode = "[list]\n[*]Premier\n[*][b]Deuxième[/b]\n[list][*]Sous-point[/list]\n[/list]\
                      [olist][*]Un[*]Deux[/olist]";
        assert_eq!(md(bbcode), "- Premier\n- **Deuxième**\n  - Sous-point\n\n1. Un\n2. Deux");
    }

    #[test]
    fn links_keep_their_label_and_target() {
        assert_eq!(md("[url=https://robrun.example/wiki]le wiki[/url]"), "[le wiki](https://robrun.example/wiki)");
        assert_eq!(md("[url=\"https://a.example\"][/url]"), "https://a.example");
        assert_eq!(md("[url]https://b.example[/url]"), "https://b.example");
        assert_eq!(md("[url=https://c.example][b]Lien[/b][/url]"), "[**Lien**](https://c.example)");
    }

    #[test]
    fn images_are_removed_and_the_first_one_illustrates_the_message() {
        let converted =
            to_markdown("[img]{STEAM_CLAN_IMAGE}/45/abc.png[/img]Texte[img src=\"https://cdn.example/b.jpg\"][/img]");
        assert_eq!(converted.markdown, "Texte");
        assert_eq!(converted.image.as_deref(), Some("https://clan.akamai.steamstatic.com/images/45/abc.png"));
        assert_eq!(to_markdown("Sans image").image, None);
    }

    #[test]
    fn videos_quotes_and_code_stay_readable() {
        assert_eq!(md("[previewyoutube=dQw4w9WgXcQ;full][/previewyoutube]"), "https://youtu.be/dQw4w9WgXcQ");
        assert_eq!(md("[quote=Kefir]Ligne 1\nLigne 2[/quote]"), "> Ligne 1\n> Ligne 2");
        assert_eq!(md("[code]let [b]x[/b] = 1;[/code]"), "```\nlet x = 1;\n```");
    }

    #[test]
    fn broken_or_unknown_markup_never_loses_text() {
        assert_eq!(md("Prix [5 €] [b]gras"), "Prix [5 €] **gras**");
        assert_eq!(md("[inconnu]texte[/inconnu] fin[/b]"), "texte fin");
        assert_eq!(md("Tom &amp; Jerry &quot;ok&quot;"), "Tom & Jerry \"ok\"");
        assert_eq!(md(""), "");
    }

    /// Patch note telle que Steam la renvoie (extrait réaliste).
    #[test]
    fn a_real_patch_note_reads_well_on_discord() {
        let bbcode = "[img]{STEAM_CLAN_IMAGE}/45/banner.png[/img]\n\
            [h2]Patch 0.3.2[/h2]\n\
            Hey runners! Here is what changed:\n\
            [h3]Fixes[/h3]\n\
            [list]\n[*]Fixed a crash when [b]raiding[/b] a base\n[*]Turrets no longer shoot allies\n[/list]\n\n\n\
            Join us on [url=https://discord.gg/robrun]Discord[/url]!";
        let converted = to_markdown(bbcode);
        assert_eq!(
            converted.markdown,
            "## Patch 0.3.2\n\nHey runners! Here is what changed:\n\n### Fixes\n\n\
             - Fixed a crash when **raiding** a base\n- Turrets no longer shoot allies\n\n\
             Join us on [Discord](https://discord.gg/robrun)!"
        );
        assert!(converted.image.is_some());
    }

    #[test]
    fn hostile_nesting_never_overflows_the_stack() {
        let lists = "[list]".repeat(10_000);
        let bolds = format!("{}fin", "[b]".repeat(50_000));
        // Au-delà de la profondeur bornée, les balises restent du texte : rien ne se perd.
        let out = md(&lists);
        assert!(out.contains("[list][list]"), "{}", &out[..out.len().min(300)]);
        let out = md(&bolds);
        assert!(out.contains("[b]fin"), "{}", &out[out.len().saturating_sub(80)..]);
    }

    #[test]
    fn noparse_keeps_tags_as_written_and_ordered_lists_count_kept_items() {
        assert_eq!(md("[noparse][b]bold tag[/b] [i][/noparse]"), "[b]bold tag[/b] [i]");
        assert_eq!(md("[olist][*]Un[*][*]Deux[/olist]"), "1. Un\n2. Deux");
    }
}
