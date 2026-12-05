//! Panneau « Qui est en jeu » : message permanent, édité sur place à chaque
//! relève. Membres liés regroupés par équipe du ou des cycles en cours, avec
//! l'indicateur « trio complet en jeu » ; les comptes masqués n'y figurent pas.

use super::{
    State,
    service::{self, Presence},
    store,
};
use crate::{
    context::Ctx,
    discord::{
        components::{self, ButtonExt as _, container, separator, text_display, text_displays},
        messages::{self, Outgoing, parse_id},
        site,
    },
    modules::equipes::service::Team,
    util::{
        format::{ListBlock, V2_TEXT_LIMIT, pack_blocks},
        ids::encode_custom_id,
    },
};
use anyhow::Result;
use std::{
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash as _, Hasher as _},
    sync::{LazyLock, Mutex},
};
use twilight_model::channel::message::{Component, component::ButtonStyle};

/// Équipe telle que le panneau la montre.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeamView {
    pub name: String,
    /// Serveur de jeu du cycle, quand plusieurs cycles sont en cours.
    pub server: Option<String>,
    /// Membres, titulaires d'abord.
    pub members: Vec<String>,
}

/// Équipes des cycles en cours (serveur de jeu, équipes), le prochain wipe d'abord.
pub fn team_views(cycles: &[(String, Vec<Team>)]) -> Vec<TeamView> {
    let several = cycles.len() > 1;
    cycles
        .iter()
        .flat_map(|(server, teams)| {
            teams.iter().map(move |team| TeamView {
                name: team.name.clone(),
                server: several.then(|| server.clone()),
                members: team.members.iter().map(|m| m.user_id.clone()).collect(),
            })
        })
        .collect()
}

/// Taille d'un groupe en jeu.
pub const TRIO: usize = 3;

/// Trois membres de l'équipe au moins sont en jeu.
pub fn trio_complete(team: &TeamView, playing: &HashSet<&str>) -> bool {
    team.members.iter().filter(|id| playing.contains(id.as_str())).count() >= TRIO
}

fn emoji(state: &State) -> &'static str {
    match state {
        State::InGame => "🎮",
        State::Other(_) | State::Online => "🟢",
        State::Offline => "⚫",
        State::Private => "🔒",
    }
}

/// État lisible : « en jeu depuis … », « sur Rust », « hors ligne »…
fn state_label(presence: &Presence) -> String {
    match &presence.state {
        State::InGame => format!("en jeu depuis <t:{}:R>", presence.since.unix()),
        State::Other(game) if !game.is_empty() => format!("en ligne, sur {game}"),
        State::Other(_) | State::Online => "en ligne".to_owned(),
        State::Offline => "hors ligne".to_owned(),
        State::Private => "profil privé".to_owned(),
    }
}

/// Salon vocal d'un membre en vocal : `Some(id)` s'il est visible du clan,
/// `None` pour un vocal privé (vocal d'équipe…), qui n'est pas mentionné.
pub type VoiceMap = HashMap<String, Option<String>>;

/// « · 🔊 <#salon> » pour un membre en vocal, « · 🔊 vocal privé », rien sinon.
fn voice_suffix(voice: &VoiceMap, user: &str) -> String {
    match voice.get(user) {
        Some(Some(channel)) => format!(" · 🔊 <#{channel}>"),
        Some(None) => " · 🔊 vocal privé".to_owned(),
        None => String::new(),
    }
}

fn member_line(presence: &Presence, voice: &VoiceMap) -> String {
    let user = &presence.link.user_id;
    format!("{} <@{user}> — {}{}", emoji(&presence.state), state_label(presence), voice_suffix(voice, user))
}

/// Rang d'affichage : en jeu, en ligne, privé, hors ligne.
fn rank(state: &State) -> u8 {
    match state {
        State::InGame => 0,
        State::Other(_) | State::Online => 1,
        State::Private => 2,
        State::Offline => 3,
    }
}

/// Bouton de l'abonnement « préviens-moi quand mon équipe se connecte ».
pub fn watch_button() -> Component {
    Component::Button(
        components::button(
            encode_custom_id(super::interactions::NAMESPACE, "watch", "panel", None),
            "Préviens-moi quand mon équipe se connecte",
            ButtonStyle::Secondary,
        )
        .with_emoji("🔔"),
    )
}

/// Rendu du panneau : données → composants, sans accès à Discord ni à la base.
/// `voice` : salon vocal de chaque membre qui est en vocal.
pub fn render(presences: &[Presence], teams: &[TeamView], voice: &VoiceMap) -> Vec<Component> {
    let visible: HashMap<&str, &Presence> =
        presences.iter().filter(|p| !p.link.hidden).map(|p| (p.link.user_id.as_str(), p)).collect();
    let playing: HashSet<&str> =
        visible.values().filter(|p| p.state == State::InGame).map(|p| p.link.user_id.as_str()).collect();
    let online = visible.values().filter(|p| rank(&p.state) == 1).count();

    let mut header = format!("## 🎮 Qui est en jeu\n**{}** en jeu · **{online}** en ligne", playing.len());
    header.push_str(&format!(" · {} compte{} lié{}", visible.len(), plural(visible.len()), plural(visible.len())));
    let talking = visible.keys().filter(|user| voice.contains_key(**user)).count();
    if talking > 0 {
        header.push_str(&format!(" · 🔊 **{talking}** en vocal"));
    }

    let mut blocks = Vec::new();
    let mut in_team: HashSet<&str> = HashSet::new();
    for team in teams {
        let mut members: Vec<&Presence> =
            team.members.iter().filter_map(|id| visible.get(id.as_str()).copied()).collect();
        if members.is_empty() {
            continue;
        }
        members.sort_by_key(|p| rank(&p.state));
        in_team.extend(members.iter().map(|p| p.link.user_id.as_str()));
        let mut title = format!("**{}**", team.name);
        if let Some(server) = &team.server {
            title.push_str(&format!(" ({server})"));
        }
        if trio_complete(team, &playing) {
            title.push_str(" · 🔥 trio complet en jeu");
        }
        blocks.push(ListBlock {
            header: title,
            lines: members.into_iter().map(|p| member_line(p, voice)).collect(),
            empty: String::new(),
        });
    }

    let mut rest: Vec<&Presence> =
        visible.values().copied().filter(|p| !in_team.contains(p.link.user_id.as_str())).collect();
    rest.sort_by(|a, b| (rank(&a.state), &a.link.user_id).cmp(&(rank(&b.state), &b.link.user_id)));
    let suffix = if teams.is_empty() { "" } else { ", sans équipe" };
    for (state_rank, title) in [(0, "🎮 En jeu"), (1, "🟢 En ligne"), (2, "🔒 Profil privé"), (3, "⚫ Hors ligne")]
    {
        let lines: Vec<String> = rest
            .iter()
            .filter(|p| rank(&p.state) == state_rank)
            .map(|p| {
                let user = &p.link.user_id;
                let suffix = voice_suffix(voice, user);
                match &p.state {
                    State::InGame | State::Other(_) => format!("<@{user}> — {}{suffix}", state_label(p)),
                    _ => format!("<@{user}>{suffix}"),
                }
            })
            .collect();
        if !lines.is_empty() {
            blocks.push(ListBlock {
                header: format!("{title}{suffix} ({})", lines.len()),
                lines,
                empty: String::new(),
            });
        }
    }

    let body = if visible.is_empty() {
        "Personne n'a encore lié son compte Steam.".to_owned()
    } else {
        // Les blocs sont joints par une ligne vide : sa place est réservée.
        let budget = V2_TEXT_LIMIT.saturating_sub(header.len() + 2 * blocks.len() + 64);
        pack_blocks(&blocks, budget).join("\n\n")
    };

    let accent = if playing.is_empty() { 0x747f8d } else { 0x57f287 };
    let mut inner = vec![text_display(header), separator()];
    inner.extend(text_displays(&body));
    inner.push(separator());
    inner.push(components::row(vec![watch_button()]));
    vec![container(Some(accent), inner)]
}

fn plural(count: usize) -> &'static str {
    crate::util::format::plural(count)
}

/// Empreinte du dernier rendu publié par serveur : le message n'est édité que
/// s'il change (les durées « depuis » sont des horodatages que Discord anime).
static PUBLISHED: LazyLock<Mutex<HashMap<String, u64>>> = LazyLock::new(Mutex::default);

fn fingerprint(message: &Outgoing) -> u64 {
    let mut hasher = DefaultHasher::new();
    serde_json::to_string(&message.components).unwrap_or_default().hash(&mut hasher);
    hasher.finish()
}

/// Met à jour le panneau « Qui est en jeu » du serveur s'il est configuré.
/// `force` : publie même si rien n'a changé depuis le dernier rendu.
pub async fn refresh(ctx: &Ctx, guild: &str, force: bool) -> Result<()> {
    let mut config = store::config(&ctx.db, guild).await?;
    let Some(channel_id) = config.presence_channel_id.as_deref().and_then(parse_id) else {
        return Ok(());
    };
    let presences = service::roster(&ctx.db, guild).await?;
    let mut cycles = Vec::new();
    for cycle in crate::modules::cycle::service::active(&ctx.db, guild).await? {
        let teams = crate::modules::equipes::service::board(&ctx.db, guild, &cycle.id).await?;
        cycles.push((cycle.server_id, teams));
    }
    let member_role = crate::modules::permissions::service::roles(&ctx.db, guild).await?.member;
    let voice: VoiceMap = parse_id(guild)
        .map(|guild_id| {
            super::in_voice(ctx, guild_id)
                .into_iter()
                .map(|(user, channel)| {
                    let public = super::voice_is_public(ctx, guild_id, &channel, member_role.as_deref());
                    (user, public.then_some(channel))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut components = render(&presences, &team_views(&cycles), &voice);
    site::attach_page(ctx, guild, site::Page::Membres, &mut components);
    let message = Outgoing::components_v2(components);
    let print = fingerprint(&message);
    let unchanged = PUBLISHED.lock().unwrap_or_else(|p| p.into_inner()).get(guild) == Some(&print);
    if unchanged && !force {
        return Ok(());
    }
    let known = config.presence_message_id.as_deref().and_then(parse_id);
    if let Some(message_id) = messages::upsert(ctx, channel_id, known, &message).await? {
        config.presence_message_id = Some(message_id.to_string());
        store::save_config(&ctx.db, guild, &config).await?;
    }
    PUBLISHED.lock().unwrap_or_else(|p| p.into_inner()).insert(guild.to_owned(), print);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discord::components::{v2_text, v2_usage};
    use crate::modules::steam::service::Link;
    use crate::util::{format::V2_COMPONENT_LIMIT, time::DbTime};
    use chrono::TimeZone as _;

    fn presence(user: &str, state: State) -> Presence {
        Presence {
            link: Link {
                user_id: user.to_owned(),
                steam_id: "76561198000000001".into(),
                persona_name: None,
                avatar_url: None,
                verified: true,
                hidden: false,
            },
            state,
            since: DbTime(chrono::Utc.with_ymd_and_hms(2026, 12, 5, 18, 0, 0).unwrap()),
        }
    }

    fn team(name: &str, members: &[&str]) -> TeamView {
        TeamView { name: name.into(), server: None, members: members.iter().map(|m| (*m).to_owned()).collect() }
    }

    #[test]
    fn members_are_grouped_by_team_with_the_full_trio_flag() {
        let presences = [
            presence("1", State::InGame),
            presence("2", State::InGame),
            presence("3", State::InGame),
            presence("4", State::InGame),
            presence("5", State::Online),
            presence("6", State::Offline),
            presence("7", State::Private),
            presence("8", State::Other("Rust".into())),
        ];
        let teams = [team("Les Rats", &["1", "2", "3"]), team("Les Loups", &["4", "5"])];
        let text = v2_text(&render(&presences, &teams, &VoiceMap::new()));

        assert!(text.contains("**4** en jeu · **2** en ligne · 8 comptes liés"), "{text}");
        assert!(text.contains("**Les Rats** · 🔥 trio complet en jeu"), "{text}");
        assert!(text.contains("**Les Loups**\n🎮 <@4> — en jeu depuis <t:"), "{text}");
        assert!(!text.contains("**Les Loups** · 🔥"), "deux en jeu : pas de trio");
        // Sans équipe : par état.
        assert!(text.contains("🟢 En ligne, sans équipe (1)\n<@8> — en ligne, sur Rust"), "{text}");
        assert!(text.contains("🔒 Profil privé, sans équipe (1)\n<@7>"), "{text}");
        assert!(text.contains("⚫ Hors ligne, sans équipe (1)\n<@6>"), "{text}");
        // Un membre d'équipe n'est pas répété plus bas.
        assert_eq!(text.matches("<@1>").count(), 1);
    }

    #[test]
    fn hidden_accounts_do_not_appear() {
        let mut hidden = presence("9", State::InGame);
        hidden.link.hidden = true;
        let presences = [hidden, presence("1", State::InGame), presence("2", State::InGame)];
        // Le membre masqué ne complète pas le trio.
        let text = v2_text(&render(&presences, &[team("Rats", &["1", "2", "9"])], &VoiceMap::new()));
        assert!(!text.contains("<@9>"), "{text}");
        assert!(!text.contains("trio complet"));
        assert!(text.contains("**2** en jeu"));
    }

    #[test]
    fn without_cycle_or_link_the_panel_still_reads_well() {
        let text = v2_text(&render(&[], &[], &VoiceMap::new()));
        assert!(text.contains("Personne n'a encore lié son compte Steam."));
        let text = v2_text(&render(&[presence("1", State::Online)], &[], &VoiceMap::new()));
        assert!(text.contains("🟢 En ligne (1)\n<@1>"), "pas de « sans équipe » sans cycle : {text}");
    }

    #[test]
    fn a_full_clan_stays_within_discord_limits() {
        let presences: Vec<Presence> = (0..100)
            .map(|i| {
                presence(&format!("1000000000000000{i:02}"), if i % 3 == 0 { State::InGame } else { State::Offline })
            })
            .collect();
        let teams: Vec<TeamView> = (0..30)
            .map(|t| {
                let ids: Vec<String> = (0..3).map(|i| format!("1000000000000000{:02}", t * 3 + i)).collect();
                TeamView { name: format!("Équipe numéro {t}"), server: Some("EU-0 1810".into()), members: ids }
            })
            .collect();
        // Tout le monde en vocal : la ligne la plus longue possible.
        let voice: VoiceMap =
            presences.iter().map(|p| (p.link.user_id.clone(), Some("1000000000000000999".to_owned()))).collect();
        let components = render(&presences, &teams, &voice);
        let (bytes, count) = v2_usage(&components);
        assert!(bytes <= V2_TEXT_LIMIT, "{bytes} octets");
        assert!(count <= V2_COMPONENT_LIMIT, "{count} composants");
        assert!(v2_text(&components).contains("… et"), "le surplus est résumé");
    }

    #[test]
    fn members_in_voice_are_marked_with_their_channel() {
        let presences = [presence("1", State::InGame), presence("2", State::Offline), presence("3", State::Online)];
        let voice =
            VoiceMap::from([("1".to_owned(), Some("555".to_owned())), ("2".to_owned(), Some("666".to_owned()))]);
        let text = v2_text(&render(&presences, &[team("Rats", &["1"])], &voice));
        assert!(text.contains("🎮 <@1> — en jeu depuis <t:1796493600:R> · 🔊 <#555>"), "{text}");
        // Hors ligne sur Steam mais en vocal : marqué aussi.
        assert!(text.contains("<@2> · 🔊 <#666>"), "{text}");
        assert!(!text.contains("<@3> · 🔊"), "{text}");
        assert!(text.contains("🔊 **2** en vocal"), "{text}");
    }

    #[test]
    fn a_private_voice_is_marked_without_naming_it() {
        let presences = [presence("1", State::InGame)];
        let voice = VoiceMap::from([("1".to_owned(), None)]);
        let text = v2_text(&render(&presences, &[team("Rats", &["1"])], &voice));
        assert!(text.contains("· 🔊 vocal privé"), "{text}");
        assert!(!text.contains("<#"), "{text}");
    }

    #[test]
    fn several_cycles_name_the_game_server() {
        let cycle = |_: &str, server: &str| server.to_owned();
        let board = |name: &str| Team {
            id: name.into(),
            cycle_id: "c".into(),
            name: name.into(),
            color: None,
            captain_id: "1".into(),
            voice_channel_id: None,
            thread_id: None,
            members: Vec::new(),
        };
        let one = team_views(&[(cycle("a", "EU-0 1810"), vec![board("Rats")])]);
        assert_eq!(one[0].server, None);
        let two = team_views(&[
            (cycle("a", "EU-0 1810"), vec![board("Rats")]),
            (cycle("b", "US-0 3324"), vec![board("Loups")]),
        ]);
        assert_eq!(two.iter().map(|t| t.server.as_deref()).collect::<Vec<_>>(), [Some("EU-0 1810"), Some("US-0 3324")]);
    }
}
