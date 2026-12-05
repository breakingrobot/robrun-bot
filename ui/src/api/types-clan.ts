/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : accueil en direct, cycles, équipes,
 * membres et comptes Steam, carte de chaleur.
 */

import type { MemberRef, Page } from './types'

// ---------------------------------------------------------------------------
// Steam

/** Ce que Steam montre d'un membre lié : ROB RUN, autre jeu, en ligne, hors ligne, profil privé. */
export type PresenceState = 'ingame' | 'other' | 'online' | 'offline' | 'private'

export type SteamAccount = {
  /** SteamID64. */
  steamId: string
  personaName: string | null
  avatarUrl: string | null
  profileUrl: string
  /** Prouvé par la connexion Steam (sinon lié en secours par le staff). */
  verified: boolean
  /** Masqué aux autres membres (le staff le voit toujours). */
  hidden: boolean
}

export type SteamPresence = { state: PresenceState; gameName: string | null; since: string }

// ---------------------------------------------------------------------------
// Accueil en direct — GET /api/guilds/:g/accueil (`steam.voir`)

export type TeamTag = { id: string; name: string; color: number | null }

/** Salon vocal, seulement s'il est visible de la personne connectée sur Discord. */
export type VoiceTag = { channelId: string; name: string }

export type PlayerInGame = {
  member: MemberRef
  steam: SteamAccount
  since: string
  team: TeamTag | null
  voice: VoiceTag | null
}

export type TeamInGame = { cycleId: string; team: TeamTag; players: MemberRef[]; trioInGame: boolean }

export type Home = {
  /** Heure du serveur, pour caler les comptes à rebours. */
  now: string
  inGame: PlayerInGame[]
  cycles: CycleSummary[]
  teams: TeamInGame[]
}

// ---------------------------------------------------------------------------
// Cycles (membres du clan)
// GET  /api/guilds/:g/cycles?page            → Cycles
// GET  /api/guilds/:g/cycles/:cycle          → CycleDetail
// POST /api/guilds/:g/cycles  CycleOpen      → CycleSummary (`cycle.gerer`)
// PUT  /api/guilds/:g/cycles/:cycle/wipe  { wipeAt }   (`cycle.gerer`)
// POST /api/guilds/:g/cycles/:cycle/cloture            (`cycle.gerer`)
// PUT  /api/guilds/:g/objectifs/:day  { text }  → Goal[] (`cycle.objectifs`, texte vide = retirer)
// POST /api/guilds/:g/propositions  ProposalCreate → Vote (`cycle.voter`, ne vote pas ; déjà proposé : inchangé)
// PUT  /api/guilds/:g/propositions/:id/vote        → Vote (`cycle.voter`, la voix quitte la précédente)

/** Calcul (ouverture + 7 jours), estimation de ROB RUN Status, saisie à la main. */
export type WipeSource = 'calcul' | 'estimation' | 'manuel'

export type CycleSummary = {
  id: string
  /** Forme canonique (`EU-0 1810`). */
  serverId: string
  serverName: string | null
  openedAt: string
  wipeAt: string
  wipeSource: WipeSource
  /** `null` : cycle en cours. */
  closedAt: string | null
  /** Jour du cycle (1 à 7) ; `null` avant l'ouverture, après le wipe ou une fois clos. */
  day: number | null
  /** `null` une fois le wipe passé ou le cycle clos. */
  secondsLeft: number | null
}

export type Goal = { day: number; text: string }

export type Proposal = { id: string; serverId: string; serverName: string | null; votes: number; mine: boolean }

export type Vote = { proposals: Proposal[] }

export type Cycles = {
  now: string
  active: CycleSummary[]
  archive: Page<CycleSummary>
  goals: Goal[]
  vote: Vote
}

export type MemberPlaytime = { member: MemberRef; seconds: number }

export type CycleDetail = {
  now: string
  cycle: CycleSummary
  goals: Goal[]
  teams: TeamView[]
  playtime: MemberPlaytime[]
}

/** Au moins une heure : l'ouverture (wipe = ouverture + 7 jours) ou le wipe. */
export type CycleOpen = {
  serverId: string
  serverName?: string | null
  openedAt?: string | null
  wipeAt?: string | null
}

// ---------------------------------------------------------------------------
// Équipes (membres du clan) — toutes les écritures renvoient le tableau à jour (`Board`)
// GET    /api/guilds/:g/cycles/:cycle/equipes
// POST   /api/guilds/:g/cycles/:cycle/equipes  { name, color }   (`equipe.rejoindre`, Steam lié)
// POST   /api/guilds/:g/cycles/:cycle/reserve  { userId? }      (soi-même, ou `equipe.gerer`)
// DELETE /api/guilds/:g/cycles/:cycle/reserve/:user
// POST   /api/guilds/:g/cycles/:cycle/completion                (`equipe.gerer`)
// PATCH  /api/guilds/:g/equipes/:team  { name, color }          (capitaine ou `equipe.gerer`)
// DELETE /api/guilds/:g/equipes/:team                           (`equipe.gerer` seulement)
// POST   /api/guilds/:g/equipes/:team/membres  { role, userId? } (soi-même ; un autre : capitaine ou `equipe.gerer`)
// DELETE /api/guilds/:g/equipes/:team/membres/:user
// PUT    /api/guilds/:g/equipes/:team/capitaine  { userId }
// POST   /api/guilds/:g/equipes/:team/reconduction  { cycleId }

export type TeamRole = 'titulaire' | 'remplacant'

export type TeamMemberView = {
  member: MemberRef
  /** Créneau horaire habituel (« 21 h - 1 h »). */
  slot: string | null
  /** `null` : compte Steam non lié, ou masqué à la personne connectée. */
  inGame: boolean | null
}

export type TeamView = {
  id: string
  cycleId: string
  name: string
  /** `0xRRGGBB` en entier. */
  color: number | null
  captain: MemberRef
  /** Le trio : 3 places au plus, par ancienneté. */
  titulaires: TeamMemberView[]
  remplacants: TeamMemberView[]
  full: boolean
  /** Trois membres de l'équipe en jeu, remplaçants compris. */
  trioInGame: boolean
  /** Capitaine, ou `equipe.gerer`. */
  canManage: boolean
}

export type MyBoard = {
  /** Compte Steam lié : condition pour s'inscrire. */
  linked: boolean
  titulaireOf: string | null
  remplacantOf: string[]
  inReserve: boolean
  slot: string | null
}

export type Board = {
  cycle: CycleSummary
  teams: TeamView[]
  reserve: TeamMemberView[]
  me: MyBoard
  /** `equipe.gerer`. */
  canManageAll: boolean
}

export type TeamInput = { name: string; color?: number | null }

export type TeamJoin = { role: TeamRole; userId?: string | null }

// ---------------------------------------------------------------------------
// Membres
// GET    /api/guilds/:g/membres                 (`steam.voir`)
// GET    /api/guilds/:g/membres/:user           (la sienne, ou `membre.fiche`)
// PUT    /api/guilds/:g/membres/:user/creneau  { slot }
// PATCH  /api/guilds/:g/membres/:user/steam  { hidden }   (soi-même)
// PUT    /api/guilds/:g/membres/:user/steam  { profile }  (`steam.lier_autrui`, liaison de secours)
// DELETE /api/guilds/:g/membres/:user/steam               (soi-même, ou `steam.lier_autrui`) → 204
// Lier son propre compte : GET /auth/steam?serveur=:g (connexion Steam, hors API).

/** Champs Steam à `null` quand le compte n'est pas lié ou qu'il est masqué à la personne connectée. */
export type MemberRow = {
  member: MemberRef
  /** Connu du staff et du membre lui-même (`null` sinon, sauf compte visible). */
  linked: boolean | null
  steam: SteamAccount | null
  presence: SteamPresence | null
  /** Temps de jeu des 7 derniers jours, en secondes. */
  playtimeWeek: number | null
  /** Fin de la dernière session de jeu, pour le filtre d'inactivité. */
  lastSessionAt: string | null
}

export type Members = {
  items: MemberRow[]
  /** Voit tous les comptes, masqués compris, et qui n'est pas lié. */
  staff: boolean
}

export type MemberTeam = {
  teamId: string
  cycleId: string
  serverId: string
  name: string
  color: number | null
  role: TeamRole
  captain: boolean
}

/** Dernier relevé du temps de jeu total sur Steam (une fois par jour). */
export type SteamPlaytime = {
  /** Minutes depuis toujours ; `null` si les détails de jeu sont privés. */
  totalMinutes: number | null
  /** Minutes sur les 2 dernières semaines ; `null` si privés. */
  recentMinutes: number | null
  /** Steam ne renvoie rien : les détails de jeu du profil sont privés. */
  private: boolean
  checkedAt: string
}

export type MemberSheet = {
  member: MemberRef
  me: boolean
  linked: boolean
  steam: SteamAccount | null
  presence: SteamPresence | null
  slot: string | null
  teams: MemberTeam[]
  /** 30 derniers jours, du plus ancien à aujourd'hui (`YYYY-MM-DD`, jour de Paris). */
  playtimeByDay: { day: string; seconds: number }[]
  /** Temps total relevé sur Steam ; `null` : pas lié ou pas encore relevé. */
  steamPlaytime: SteamPlaytime | null
}

// ---------------------------------------------------------------------------
// Carte de chaleur — GET /api/guilds/:g/carte-chaleur?jours (1 à 90, 28 par défaut ; `steam.voir`)

export type HeatCell = {
  /** Lundi = 0, dimanche = 6. */
  weekday: number
  /** Heure de Paris, 0 à 23. */
  hour: number
  /** Temps de jeu cumulé dans la case sur la période. */
  seconds: number
  /** Membres différents vus en jeu dans la case. */
  players: number
}

export type Heatmap = { from: string; to: string; days: number; cells: HeatCell[] }
