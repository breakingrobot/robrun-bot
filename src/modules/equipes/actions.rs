//! Gestes sur les équipes, communs aux boutons du panneau et aux commandes
//! `/equipe` : droits, Steam, écriture, salons, panneau, journal.

use super::{
    panel,
    rights::{self, Actor, TeamAction},
    salons,
    service::{self, Created, Edited, Joined, Left, NAME_MAX, NewTeam, Renewed, Role, SLOT_MAX, Team},
    views::{self, CycleBoard, CycleView, Ephemeral, Listed},
};
use crate::{
    discord::{
        interaction::{GUILD_ONLY, Ix, Reply},
        members,
        messages::parse_id,
    },
    modules::{
        audit::{self, Action, Entry},
        permissions::{self, Perm},
        steam::service as steam,
    },
    util::{
        format::{MESSAGE_LIMIT, mention, truncate},
        time::DbTime,
    },
};
use anyhow::Result;
use std::collections::HashMap;

pub const NO_CYCLE: &str = views::NO_CYCLE;
pub const NO_STEAM: &str = "Il te faut un compte Steam lié pour t'inscrire en équipe ou à la réserve. Lie-le avec le \
                            bouton « Lier mon compte » du panneau Steam, puis réessaie.";
const NO_TEAM: &str = "Équipe introuvable, ou son cycle est clos.";

/// Serveur Discord de l'interaction, ou réponse « en serveur uniquement ».
async fn guild_of(ix: &Ix) -> Result<Option<String>> {
    match ix.guild_id() {
        Some(guild_id) => Ok(Some(guild_id.to_string())),
        None => {
            ix.reply(Reply::ephemeral(GUILD_ONLY)).await?;
            Ok(None)
        }
    }
}

pub async fn reply(ix: &Ix, view: Ephemeral) -> Result<()> {
    ix.reply(Reply::ephemeral(view.content).with_components(view.components)).await
}

/// Réponse éphémère, tronquée à la limite d'un message Discord.
async fn say(ix: &Ix, text: impl Into<String>) -> Result<()> {
    ix.reply(Reply::ephemeral(truncate(&text.into(), MESSAGE_LIMIT))).await
}

/// Droit de s'inscrire : `equipe.rejoindre` et compte Steam lié. Répond le refus.
async fn may_sign_up(ix: &Ix, guild: &str) -> Result<bool> {
    if !permissions::require(ix, Perm::EquipeRejoindre).await? {
        return Ok(false);
    }
    if steam::link_of(&ix.ctx.db, guild, &ix.user_id().to_string()).await?.is_none() {
        say(ix, NO_STEAM).await?;
        return Ok(false);
    }
    Ok(true)
}

/// La personne qui agit, avec son droit `equipe.gerer`.
async fn actor(ix: &Ix) -> Result<(String, bool)> {
    Ok((ix.user_id().to_string(), permissions::can(ix, Perm::EquipeGerer).await?))
}

/// Noms affichés des membres des équipes, pour les menus.
pub fn names(ix: &Ix, boards: &[CycleBoard]) -> HashMap<String, String> {
    let Some(guild_id) = ix.guild_id() else {
        return HashMap::new();
    };
    boards
        .iter()
        .flat_map(|board| board.teams.iter().flat_map(|team| team.members.iter()))
        .filter_map(|member| {
            let user_id = parse_id(&member.user_id)?;
            Some((member.user_id.clone(), members::display_name(&ix.ctx, guild_id, user_id)?))
        })
        .collect()
}

/// Équipe d'un cycle en cours de ce serveur, ou réponse « introuvable ».
async fn open_team(ix: &Ix, guild: &str, team_id: &str) -> Result<Option<(CycleView, Team)>> {
    for board in panel::boards(&ix.ctx.db, guild).await? {
        if let Some(team) = board.teams.into_iter().find(|team| team.id == team_id) {
            return Ok(Some((board.cycle, team)));
        }
    }
    say(ix, NO_TEAM).await?;
    Ok(None)
}

/// Cycle visé : celui donné, sinon le seul en cours. `None` après avoir
/// répondu (aucun cycle, ou plusieurs sans précision).
async fn cycle_of(ix: &Ix, guild: &str, given: Option<&str>, several: &str) -> Result<Option<CycleView>> {
    let cycles: Vec<CycleView> = panel::boards(&ix.ctx.db, guild).await?.into_iter().map(|board| board.cycle).collect();
    let found = match given {
        Some(id) => cycles.iter().find(|cycle| cycle.id == id).cloned(),
        None if cycles.len() == 1 => cycles.first().cloned(),
        None if cycles.is_empty() => None,
        None => {
            say(ix, several).await?;
            return Ok(None);
        }
    };
    if found.is_none() {
        say(ix, if cycles.is_empty() { NO_CYCLE } else { "Ce serveur de jeu n'a pas de cycle en cours." }).await?;
    }
    Ok(found)
}

/// Après un changement de membres : salons de l'équipe et panneau.
async fn after_change(ix: &Ix, guild: &str, team_id: &str) {
    salons::sync(&ix.ctx, guild, team_id).await;
    crate::modules::panneaux::clan_changed(&ix.ctx, guild).await;
}

/// Après un départ : l'équipe dissoute perd ses salons, sinon ils suivent les membres.
async fn after_leave(ix: &Ix, guild: &str, team_id: &str, left: &Left) {
    match left {
        Left::Disbanded(team) => {
            salons::drop_channels(&ix.ctx, team).await;
            crate::modules::panneaux::clan_changed(&ix.ctx, guild).await;
        }
        _ => after_change(ix, guild, team_id).await,
    }
}

/// Fonde une équipe. `cycle` : identifiant d'un cycle en cours, facultatif s'il n'y en a qu'un.
pub async fn create(ix: &Ix, cycle: Option<&str>, name: &str, color: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else {
        return Ok(());
    };
    if !may_sign_up(ix, &guild).await? {
        return Ok(());
    }
    let Ok(color) = views::parse_color(color) else {
        return say(ix, "Couleur illisible : donne-la en hexadécimal, par exemple `#FF8800`.").await;
    };
    let several = "Plusieurs serveurs de jeu sont en cours : précise lequel (option `serveur`).";
    let Some(cycle) = cycle_of(ix, &guild, cycle, several).await? else {
        return Ok(());
    };
    let user = ix.user_id().to_string();
    let new = NewTeam { guild: &guild, cycle_id: &cycle.id, name, color, captain: &user };
    match service::create(&ix.ctx.db, new, DbTime::now()).await? {
        Created::Team(team) => {
            say(ix, format!("Équipe **{}** créée sur {} : tu en es titulaire et capitaine.", team.name, cycle.label))
                .await?;
            after_change(ix, &guild, &team.id).await;
            Ok(())
        }
        Created::BadName => say(ix, format!("Le nom doit faire entre 1 et {NAME_MAX} caractères.")).await,
        Created::NameTaken => say(ix, "Une équipe de ce cycle porte déjà ce nom.").await,
        Created::AlreadyTitulaire => {
            say(ix, "Tu es déjà titulaire d'une équipe sur ce serveur de jeu : quitte-la avant d'en fonder une.").await
        }
        Created::NoCycle => say(ix, NO_CYCLE).await,
    }
}

/// Rejoint une équipe comme titulaire ou remplaçant.
pub async fn join(ix: &Ix, team_id: &str, role: Role) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else {
        return Ok(());
    };
    if !may_sign_up(ix, &guild).await? {
        return Ok(());
    }
    let user = ix.user_id().to_string();
    let Some((_, team)) = open_team(ix, &guild, team_id).await? else {
        return Ok(());
    };
    match service::join(&ix.ctx.db, &guild, team_id, &user, role, DbTime::now()).await? {
        Joined::Joined => {
            let place = if role == Role::Titulaire { "titulaire" } else { "remplaçant" };
            say(ix, format!("Tu es {place} de **{}**.", team.name)).await?;
            after_change(ix, &guild, team_id).await;
            Ok(())
        }
        Joined::Full => say(ix, "Les trois places de titulaire sont prises : rejoins l'équipe comme remplaçant.").await,
        Joined::AlreadyTitulaire => {
            say(ix, "Tu es déjà titulaire d'une autre équipe sur ce serveur de jeu : tu peux être remplaçant ici.")
                .await
        }
        Joined::NoTeam => say(ix, NO_TEAM).await,
    }
}

/// Quitte une équipe ; sans équipe précisée, la seule dont on fait partie, sinon un menu.
pub async fn leave(ix: &Ix, team_id: Option<&str>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else {
        return Ok(());
    };
    let user = ix.user_id().to_string();
    let team_id = match team_id {
        Some(team_id) => team_id.to_owned(),
        None => {
            let boards = panel::boards(&ix.ctx.db, &guild).await?;
            let mine = mine(&boards, &user);
            match mine.as_slice() {
                [] => return say(ix, "Tu n'es dans aucune équipe d'un cycle en cours.").await,
                [only] => only.team.id.clone(),
                _ => return reply(ix, views::leave_menu(&mine, boards.len() > 1)).await,
            }
        }
    };
    let left = service::leave(&ix.ctx.db, &guild, &team_id, &user).await?;
    let message = match &left {
        Left::NotMember => return say(ix, "Tu ne fais pas partie de cette équipe (ou son cycle est clos).").await,
        Left::Left => "Tu as quitté l'équipe.".to_owned(),
        Left::CaptainNow(heir) => format!("Tu as quitté l'équipe ; {} en est le nouveau capitaine.", mention(heir)),
        Left::Disbanded(team) => format!("Tu étais le dernier membre : l'équipe **{}** est dissoute.", team.name),
    };
    say(ix, message).await?;
    after_leave(ix, &guild, &team_id, &left).await;
    Ok(())
}

/// Équipes des cycles en cours dont `user` fait partie.
pub fn mine<'a>(boards: &'a [CycleBoard], user: &str) -> Vec<Listed<'a>> {
    views::listed(boards).into_iter().filter(|entry| entry.team.members.iter().any(|m| m.user_id == user)).collect()
}

/// « Mon équipe ».
pub async fn my_teams(ix: &Ix) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else {
        return Ok(());
    };
    let user = ix.user_id().to_string();
    let boards = panel::boards(&ix.ctx.db, &guild).await?;
    let slots = service::slots(&ix.ctx.db, &guild).await?;
    let names = names(ix, &boards);
    reply(ix, views::my_teams(&mine(&boards, &user), &user, &slots, &names)).await
}

/// Entre dans la réserve d'un cycle, ou en sort si on y est déjà.
pub async fn reserve(ix: &Ix, cycle: Option<&str>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else {
        return Ok(());
    };
    if cycle.is_none() {
        let cycles: Vec<CycleView> =
            panel::boards(&ix.ctx.db, &guild).await?.into_iter().map(|board| board.cycle).collect();
        if cycles.len() > 1 {
            return reply(ix, views::cycle_menu("reserve-pick", "Réserve de quel serveur de jeu ?", &cycles)).await;
        }
    }
    let Some(cycle) = cycle_of(ix, &guild, cycle, NO_CYCLE).await? else {
        return Ok(());
    };
    let user = ix.user_id().to_string();
    let db = &ix.ctx.db;
    if service::reserve(db, &guild, &cycle.id).await?.contains(&user) {
        service::reserve_leave(db, &guild, &cycle.id, &user).await?;
        say(ix, format!("Tu es sorti de la réserve de {}.", cycle.label)).await?;
    } else {
        if !may_sign_up(ix, &guild).await? {
            return Ok(());
        }
        if !service::reserve_join(db, &guild, &cycle.id, &user, DbTime::now()).await? {
            return say(
                ix,
                "Tu es déjà titulaire d'une équipe sur ce serveur de jeu : la réserve est pour les autres.",
            )
            .await;
        }
        say(ix, format!("Tu es dans la réserve de {} : le staff peut te placer dans une équipe.", cycle.label)).await?;
    }
    crate::modules::panneaux::clan_changed(&ix.ctx, &guild).await;
    Ok(())
}

/// Fixe (ou retire, texte vide) son créneau habituel.
pub async fn set_slot(ix: &Ix, slot: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else {
        return Ok(());
    };
    if !permissions::require(ix, Perm::EquipeRejoindre).await? {
        return Ok(());
    }
    if !service::set_slot(&ix.ctx.db, &guild, &ix.user_id().to_string(), slot).await? {
        return say(ix, format!("Créneau trop long : {SLOT_MAX} caractères au plus.")).await;
    }
    let message = if slot.trim().is_empty() {
        "Créneau retiré.".to_owned()
    } else {
        format!("Créneau enregistré : {}.", slot.trim())
    };
    say(ix, message).await?;
    crate::modules::panneaux::clan_changed(&ix.ctx, &guild).await;
    Ok(())
}

/// Vérifie un geste sur une équipe ; répond le refus. Rend l'équipe et
/// « fait par le staff hors de son équipe » (à journaliser).
async fn checked(ix: &Ix, guild: &str, team_id: &str, action: TeamAction<'_>) -> Result<Option<(Team, bool)>> {
    let Some((_, team)) = open_team(ix, guild, team_id).await? else {
        return Ok(None);
    };
    let (user, staff) = actor(ix).await?;
    if !rights::allowed(Actor { user: &user, staff }, &team, action) {
        let message = match action {
            TeamAction::Remove(target) if target == user => {
                "Pour partir de ton équipe, utilise **Quitter**.".to_owned()
            }
            TeamAction::Remove(_) if team.captain_id == user => {
                "Ce membre ne fait pas partie de ton équipe.".to_owned()
            }
            TeamAction::Delete => format!("« {} » est réservé au staff.", Perm::EquipeGerer.label()),
            _ => "Seuls le capitaine de l'équipe et le staff peuvent faire ça.".to_owned(),
        };
        say(ix, message).await?;
        return Ok(None);
    }
    let by_staff = team.captain_id != user;
    Ok(Some((team, by_staff)))
}

/// Change le nom et la couleur (capitaine ou staff).
pub async fn edit(ix: &Ix, team_id: &str, name: Option<&str>, color: Option<&str>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else {
        return Ok(());
    };
    let Some((team, by_staff)) = checked(ix, &guild, team_id, TeamAction::Edit).await? else {
        return Ok(());
    };
    let color = match color {
        Some(raw) => match views::parse_color(raw) {
            Ok(color) => color,
            Err(()) => return say(ix, "Couleur illisible : donne-la en hexadécimal, par exemple `#FF8800`.").await,
        },
        None => team.color,
    };
    let name = name.unwrap_or(&team.name);
    match service::edit(&ix.ctx.db, &guild, team_id, name, color).await? {
        Edited::Done => {
            if by_staff {
                let details = format!("**{}** → **{}**", team.name, name.trim());
                audit::record(ix, Entry::new(Action::TeamEdit, None, details)).await;
            }
            say(ix, format!("Équipe **{}** mise à jour.", name.trim())).await?;
            after_change(ix, &guild, team_id).await;
            Ok(())
        }
        Edited::BadName => say(ix, format!("Le nom doit faire entre 1 et {NAME_MAX} caractères.")).await,
        Edited::NameTaken => say(ix, "Une équipe de ce cycle porte déjà ce nom.").await,
        Edited::NoTeam => say(ix, NO_TEAM).await,
    }
}

/// Nomme capitaine un membre de l'équipe (capitaine ou staff).
pub async fn set_captain(ix: &Ix, team_id: &str, user: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else {
        return Ok(());
    };
    let Some((team, by_staff)) = checked(ix, &guild, team_id, TeamAction::SetCaptain).await? else {
        return Ok(());
    };
    if !service::set_captain(&ix.ctx.db, &guild, team_id, user).await? {
        return say(ix, "Ce membre ne fait pas partie de l'équipe.").await;
    }
    if by_staff {
        let details = format!("**{}** : capitaine {}", team.name, mention(user));
        audit::record(ix, Entry::new(Action::TeamEdit, Some(user.to_owned()), details)).await;
    }
    say(ix, format!("{} est le capitaine de **{}**.", mention(user), team.name)).await?;
    crate::modules::panneaux::clan_changed(&ix.ctx, &guild).await;
    Ok(())
}

/// Retire un membre de l'équipe (capitaine ou staff).
pub async fn remove(ix: &Ix, team_id: &str, user: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else {
        return Ok(());
    };
    let Some((team, by_staff)) = checked(ix, &guild, team_id, TeamAction::Remove(user)).await? else {
        return Ok(());
    };
    let left = service::leave(&ix.ctx.db, &guild, team_id, user).await?;
    let message = match &left {
        Left::NotMember => return say(ix, "Ce membre ne fait pas partie de l'équipe.").await,
        Left::Left => format!("{} a été retiré de **{}**.", mention(user), team.name),
        Left::CaptainNow(heir) => {
            format!("{} a été retiré de **{}** ; {} en est le capitaine.", mention(user), team.name, mention(heir))
        }
        Left::Disbanded(_) => format!("{} était le dernier membre : **{}** est dissoute.", mention(user), team.name),
    };
    if by_staff {
        let details = format!("**{}** : {} retiré", team.name, mention(user));
        audit::record(ix, Entry::new(Action::TeamEdit, Some(user.to_owned()), details)).await;
    }
    say(ix, message).await?;
    after_leave(ix, &guild, team_id, &left).await;
    Ok(())
}

/// Demande confirmation avant de supprimer une équipe (staff).
pub async fn ask_delete(ix: &Ix, team_id: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else {
        return Ok(());
    };
    let Some((team, _)) = checked(ix, &guild, team_id, TeamAction::Delete).await? else {
        return Ok(());
    };
    reply(ix, views::confirm_delete(&team)).await
}

/// Supprime une équipe, ses inscriptions et ses salons (staff).
pub async fn delete(ix: &Ix, team_id: &str) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else {
        return Ok(());
    };
    if checked(ix, &guild, team_id, TeamAction::Delete).await?.is_none() {
        return Ok(());
    }
    let Some(gone) = service::delete(&ix.ctx.db, &guild, team_id).await? else {
        return say(ix, NO_TEAM).await;
    };
    audit::record(ix, Entry::new(Action::TeamDelete, None, format!("**{}**", gone.name))).await;
    say(ix, format!("Équipe **{}** supprimée.", gone.name)).await?;
    salons::drop_channels(&ix.ctx, &gone).await;
    crate::modules::panneaux::clan_changed(&ix.ctx, &guild).await;
    Ok(())
}

/// Droit `equipe.gerer`, refus répondu.
async fn require_staff(ix: &Ix) -> Result<bool> {
    permissions::require(ix, Perm::EquipeGerer).await
}

/// Menu du staff.
pub async fn staff(ix: &Ix) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else {
        return Ok(());
    };
    if !require_staff(ix).await? {
        return Ok(());
    }
    let boards = panel::boards(&ix.ctx.db, &guild).await?;
    let mut renewable = Vec::new();
    for board in &boards {
        if panel::previous_cycle(&ix.ctx.db, &guild, &board.cycle.id).await?.is_some() {
            renewable.push(board.cycle.id.clone());
        }
    }
    let names = names(ix, &boards);
    reply(ix, views::staff_menu(&boards, &renewable, &names)).await
}

/// Place la réserve sur les places libres de tous les cycles en cours (staff).
pub async fn autofill(ix: &Ix) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else {
        return Ok(());
    };
    if !require_staff(ix).await? {
        return Ok(());
    }
    let boards = panel::boards(&ix.ctx.db, &guild).await?;
    if boards.is_empty() {
        return say(ix, NO_CYCLE).await;
    }
    let mut placed = Vec::new();
    for board in &boards {
        placed.extend(service::autofill(&ix.ctx.db, &guild, &board.cycle.id, DbTime::now()).await?);
    }
    if placed.is_empty() {
        return say(ix, "Rien à compléter : pas de place libre, ou personne dans la réserve.").await;
    }
    let team_name = |team_id: &str| {
        views::listed(&boards)
            .into_iter()
            .find(|e| e.team.id == team_id)
            .map(|e| e.team.name.clone())
            .unwrap_or_default()
    };
    let lines: Vec<String> =
        placed.iter().map(|(team_id, user)| format!("{} → **{}**", mention(user), team_name(team_id))).collect();
    let summary = lines.join("\n");
    let count = format!("{} placement{}", placed.len(), if placed.len() > 1 { "s" } else { "" });
    audit::record(ix, Entry::new(Action::TeamAutofill, None, format!("{count} :\n{summary}"))).await;
    say(ix, format!("{count} :\n{summary}")).await?;
    let mut teams: Vec<&str> = placed.iter().map(|(team_id, _)| team_id.as_str()).collect();
    teams.sort_unstable();
    teams.dedup();
    for team_id in teams {
        salons::sync(&ix.ctx, &guild, team_id).await;
    }
    crate::modules::panneaux::clan_changed(&ix.ctx, &guild).await;
    Ok(())
}

/// Reconduit vers un cycle en cours les équipes du cycle déclaré juste avant (staff).
pub async fn renew(ix: &Ix, to_cycle: Option<&str>) -> Result<()> {
    let Some(guild) = guild_of(ix).await? else {
        return Ok(());
    };
    if !require_staff(ix).await? {
        return Ok(());
    }
    let several = "Plusieurs serveurs de jeu sont en cours : précise vers lequel reconduire (option `serveur`).";
    let Some(target) = cycle_of(ix, &guild, to_cycle, several).await? else {
        return Ok(());
    };
    let Some(previous) = panel::previous_cycle(&ix.ctx.db, &guild, &target.id).await? else {
        return say(ix, "Aucun cycle avant celui-ci : rien à reconduire.").await;
    };
    let db = &ix.ctx.db;
    let mut renewed = Vec::new();
    let mut skipped = Vec::new();
    for team in service::board(db, &guild, &previous.id).await? {
        match service::renew(db, &guild, &team.id, &target.id, DbTime::now()).await? {
            Renewed::Team(again) => renewed.push(again),
            Renewed::NameTaken => skipped.push(team.name),
            Renewed::NoTeam | Renewed::NoCycle => {}
        }
    }
    let mut message = if renewed.is_empty() {
        format!("Aucune équipe reconduite de {} vers {}.", previous.label, target.label)
    } else {
        let names: Vec<String> = renewed.iter().map(|team| format!("**{}**", team.name)).collect();
        format!("Reconduites de {} vers {} : {}.", previous.label, target.label, names.join(", "))
    };
    if !skipped.is_empty() {
        message.push_str(&format!("\nDéjà présentes (nom pris) : {}.", skipped.join(", ")));
    }
    for team in &renewed {
        let details = format!("**{}** : {} → {}", team.name, previous.label, target.label);
        audit::record(ix, Entry::new(Action::TeamRenew, None, details)).await;
    }
    say(ix, message).await?;
    for team in &renewed {
        salons::sync(&ix.ctx, &guild, &team.id).await;
    }
    crate::modules::panneaux::clan_changed(&ix.ctx, &guild).await;
    Ok(())
}
