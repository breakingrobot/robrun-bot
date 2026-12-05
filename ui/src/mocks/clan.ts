// Maquette du clan : comptes Steam, présence, cycles, équipes, réserve, vote et carte de chaleur.
// État gardé en mémoire ; les règles reprennent l'essentiel de celles du bot (Steam lié pour
// s'inscrire, trio de 3 titulaires, un seul trio par cycle, droits du capitaine et du staff).

import type {
  Board,
  CycleDetail,
  CycleOpen,
  CycleSummary,
  Cycles,
  GuildAccess,
  Goal,
  Heatmap,
  Home,
  MemberRef,
  MemberRow,
  MemberSheet,
  Members,
  Page,
  Perm,
  PresenceState,
  Proposal,
  SteamAccount,
  TeamInput,
  TeamJoin,
  TeamMemberView,
  TeamRole,
  TeamView,
  WipeSource,
} from '@/api/types'

import { addDays, int, ME, MEMBERS, member, nextId, NOW, parisDay, random } from './fixtures'

type Route = (
  method: string,
  pattern: string,
  handler: (m: string[], p: URLSearchParams, body: unknown) => unknown,
) => void

export type ClanDeps = {
  route: Route
  requireGuild: (guildId: string, perm?: Perm | 'admin') => GuildAccess
  fail: (status: number, message: string) => Error
  paginate: <T>(items: T[], page: number, pageSize?: number) => Page<T>
  memberById: (id: string) => MemberRef
}

const HOUR = 3_600_000
const DAY = 24 * HOUR
const iso = (at: number) => new Date(at).toISOString()

// ---------------------------------------------------------------------------
// Steam

const STEAM = new Map<string, SteamAccount>()
MEMBERS.forEach((person, index) => {
  // Les quatre derniers arrivés n'ont pas encore lié leur compte.
  if (index >= 14) return
  STEAM.set(person.id, {
    steamId: `${76_561_198_000_000_000n + BigInt(index * 7919 + 3)}`,
    personaName: index === 2 ? 'BRAKK_TTV' : person.name.toLowerCase(),
    avatarUrl: null,
    profileUrl: `https://steamcommunity.com/profiles/${76_561_198_000_000_000n + BigInt(index * 7919 + 3)}`,
    verified: index !== 9,
    hidden: index === 5,
  })
})

const STATES: Record<number, PresenceState> = {
  0: 'ingame',
  1: 'ingame',
  2: 'ingame',
  3: 'online',
  4: 'ingame',
  6: 'ingame',
  7: 'ingame',
  8: 'other',
  9: 'ingame',
  10: 'private',
}

const presenceOf = (index: number) => ({
  state: STATES[index] ?? 'offline',
  gameName: STATES[index] === 'other' ? 'Deep Rock Galactic' : null,
  since: iso(NOW - (index * 17 + 12) * 60_000),
})

const VOICE: Record<number, { channelId: string; name: string } | null> = {
  0: { channelId: '1290000000000000101', name: '🔊 Les Vautours' },
  1: { channelId: '1290000000000000101', name: '🔊 Les Vautours' },
  2: { channelId: '1290000000000000101', name: '🔊 Les Vautours' },
  6: { channelId: '1290000000000000102', name: '🔊 Scorpions' },
}

const SLOTS = new Map<string, string>([
  [member(0).id, '21 h - 1 h'],
  [member(1).id, '20 h - minuit'],
  [member(4).id, 'Week-end'],
  [member(10).id, '22 h - 2 h'],
])

const indexOf = (id: string) => MEMBERS.findIndex((person) => person.id === id)

/** Temps de jeu d'un membre sur un jour (déterministe). */
const dailySeconds = (index: number, day: number) => {
  if (index >= 14) return 0
  const base = (index * 37 + day * 13) % 9
  return base < 3 ? 0 : base * 1800 + ((index + day) % 4) * 600
}

// ---------------------------------------------------------------------------
// Cycles

type CycleState = {
  id: string
  serverId: string
  serverName: string | null
  openedAt: number
  wipeAt: number
  wipeSource: WipeSource
  closedAt: number | null
}

const CYCLES: CycleState[] = [
  {
    id: 'cycle-1810',
    serverId: 'EU-0 1810',
    serverName: 'Brume Rouge',
    openedAt: NOW - 2.4 * DAY,
    wipeAt: NOW - 2.4 * DAY + 7 * DAY,
    wipeSource: 'calcul',
    closedAt: null,
  },
  {
    id: 'cycle-0422',
    serverId: 'EU-1 0422',
    serverName: 'Dune Sèche',
    openedAt: NOW - 5.8 * DAY,
    wipeAt: NOW + 1.1 * DAY,
    wipeSource: 'estimation',
    closedAt: null,
  },
  ...Array.from({ length: 11 }, (_, index): CycleState => {
    const openedAt = NOW - (9 + index * 7) * DAY
    return {
      id: `cycle-archive-${index}`,
      serverId: `EU-${index % 3} ${String(1000 + index * 137).padStart(4, '0')}`,
      serverName:
        index % 2 === 0
          ? (['Val Gris', 'Cendres', 'Marais', 'Falaises', 'Pinède', 'Glacier'][index / 2] ?? null)
          : null,
      openedAt,
      wipeAt: openedAt + 7 * DAY,
      wipeSource: index % 4 === 0 ? 'manuel' : 'calcul',
      closedAt: openedAt + 7 * DAY + HOUR,
    }
  }),
]

const summary = (cycle: CycleState): CycleSummary => {
  const open = cycle.closedAt === null
  const started = NOW >= cycle.openedAt
  const day = open && started && NOW < cycle.wipeAt ? Math.min(7, Math.floor((NOW - cycle.openedAt) / DAY) + 1) : null
  return {
    id: cycle.id,
    serverId: cycle.serverId,
    serverName: cycle.serverName,
    openedAt: iso(cycle.openedAt),
    wipeAt: iso(cycle.wipeAt),
    wipeSource: cycle.wipeSource,
    closedAt: cycle.closedAt === null ? null : iso(cycle.closedAt),
    day,
    secondsLeft: open && NOW < cycle.wipeAt ? Math.round((cycle.wipeAt - NOW) / 1000) : null,
  }
}

const active = () => CYCLES.filter((cycle) => cycle.closedAt === null).toSorted((a, b) => a.wipeAt - b.wipeAt)

const GOALS = new Map<number, string>([
  [1, 'Base de départ et premiers composants'],
  [2, 'Raid de la carrière nord'],
  [3, 'Stock de soufre : 20 000'],
  [5, 'Défense de la base principale'],
])

const goals = (): Goal[] => [...GOALS.entries()].map(([day, text]) => ({ day, text })).toSorted((a, b) => a.day - b.day)

const PROPOSALS: { id: string; serverId: string; serverName: string | null; voters: Set<string> }[] = [
  {
    id: 'prop-1',
    serverId: 'EU-0 2203',
    serverName: 'Lande Haute',
    voters: new Set([member(1).id, member(2).id, member(4).id]),
  },
  { id: 'prop-2', serverId: 'EU-2 0917', serverName: null, voters: new Set([member(0).id, member(6).id]) },
  { id: 'prop-3', serverId: 'EU-1 1188', serverName: 'Côte Morte', voters: new Set([member(8).id]) },
]

const vote = () => ({
  proposals: PROPOSALS.map((proposal): Proposal => ({
    id: proposal.id,
    serverId: proposal.serverId,
    serverName: proposal.serverName,
    votes: proposal.voters.size,
    mine: proposal.voters.has(ME.id),
  })).toSorted((a, b) => b.votes - a.votes),
})

/** Identifiant de serveur saisi librement (`eu-01810`) → forme canonique (`EU-0 1810`). */
const canonicalServer = (raw: string): string | null => {
  const match = /^\s*eu-?\s*(?<shard>\d)\s*-?\s*(?<num>\d{4})\s*$/iu.exec(raw)
  const { shard, num } = match?.groups ?? {}
  return shard && num ? `EU-${shard} ${num}` : null
}

// ---------------------------------------------------------------------------
// Équipes

type TeamState = {
  id: string
  cycleId: string
  name: string
  color: number | null
  captain: string
  members: { userId: string; role: TeamRole }[]
}

const TEAMS: TeamState[] = [
  {
    id: 'team-vautours',
    cycleId: 'cycle-1810',
    name: 'Les Vautours',
    color: 0xe6_7e_22,
    captain: member(0).id,
    members: [
      { userId: member(0).id, role: 'titulaire' },
      { userId: member(1).id, role: 'titulaire' },
      { userId: member(2).id, role: 'titulaire' },
      { userId: member(3).id, role: 'remplacant' },
    ],
  },
  {
    id: 'team-scorpions',
    cycleId: 'cycle-1810',
    name: 'Scorpions',
    color: 0x2e_cc_71,
    captain: member(6).id,
    members: [
      { userId: member(6).id, role: 'titulaire' },
      { userId: member(7).id, role: 'titulaire' },
      { userId: member(9).id, role: 'remplacant' },
    ],
  },
  {
    id: 'team-brume',
    cycleId: 'cycle-1810',
    name: 'Brume',
    color: null,
    captain: member(4).id,
    members: [{ userId: member(4).id, role: 'titulaire' }],
  },
  {
    id: 'team-nomades',
    cycleId: 'cycle-0422',
    name: 'Nomades',
    color: 0x34_98_db,
    captain: member(12).id,
    members: [
      { userId: member(12).id, role: 'titulaire' },
      { userId: member(13).id, role: 'titulaire' },
    ],
  },
]

const RESERVE = new Map<string, string[]>([
  ['cycle-1810', [member(10).id, member(11).id, member(5).id]],
  ['cycle-0422', [member(1).id]],
])

const seesAll = (guild: GuildAccess) => guild.perms.includes('membre.fiche')

/** Le compte est-il visible de la personne connectée ? */
const visibleSteam = (guild: GuildAccess, userId: string): SteamAccount | null => {
  const account = STEAM.get(userId)
  if (!account) return null
  return account.hidden && userId !== ME.id && !seesAll(guild) ? null : account
}

const inGame = (guild: GuildAccess, userId: string): boolean | null =>
  visibleSteam(guild, userId) ? presenceOf(indexOf(userId)).state === 'ingame' : null

const memberView = (guild: GuildAccess, userId: string): TeamMemberView => ({
  member: member(indexOf(userId)),
  slot: SLOTS.get(userId) ?? null,
  inGame: inGame(guild, userId),
})

const teamView = (guild: GuildAccess, team: TeamState): TeamView => {
  const titulaires = team.members
    .filter((item) => item.role === 'titulaire')
    .map((item) => memberView(guild, item.userId))
  return {
    id: team.id,
    cycleId: team.cycleId,
    name: team.name,
    color: team.color,
    captain: member(indexOf(team.captain)),
    titulaires,
    remplacants: team.members
      .filter((item) => item.role === 'remplacant')
      .map((item) => memberView(guild, item.userId)),
    full: titulaires.length >= 3,
    // Comme le bot : trois membres de l'équipe en jeu, remplaçants compris.
    trioInGame: team.members.filter((item) => memberView(guild, item.userId).inGame === true).length >= 3,
    canManage: team.captain === ME.id || guild.perms.includes('equipe.gerer'),
  }
}

const teamsOf = (cycleId: string) => TEAMS.filter((team) => team.cycleId === cycleId)

const board = (guild: GuildAccess, cycleId: string, fail: ClanDeps['fail']): Board => {
  const cycle = CYCLES.find((item) => item.id === cycleId)
  if (!cycle) throw fail(404, 'Cycle introuvable.')
  const teams = teamsOf(cycleId)
  const mine = (role: TeamRole) =>
    teams
      .filter((team) => team.members.some((item) => item.userId === ME.id && item.role === role))
      .map((team) => team.id)
  return {
    cycle: summary(cycle),
    teams: teams.map((team) => teamView(guild, team)),
    reserve: (RESERVE.get(cycleId) ?? []).map((userId) => memberView(guild, userId)),
    me: {
      linked: STEAM.has(ME.id),
      titulaireOf: mine('titulaire')[0] ?? null,
      remplacantOf: mine('remplacant'),
      inReserve: (RESERVE.get(cycleId) ?? []).includes(ME.id),
      slot: SLOTS.get(ME.id) ?? null,
    },
    canManageAll: guild.perms.includes('equipe.gerer'),
  }
}

/** Paramètre `index` d’une route, décodé. */
const at = (match: string[], index: number) => decodeURIComponent(match[index] ?? '')

/** Comme le bot : une place de titulaire sort de la réserve (un remplaçant y reste disponible). */
const leaveReserve = (cycleId: string, userId: string) => {
  RESERVE.set(
    cycleId,
    (RESERVE.get(cycleId) ?? []).filter((id) => id !== userId),
  )
}

const row = (guild: GuildAccess, person: MemberRef, index: number): MemberRow => {
  const steam = visibleSteam(guild, person.id)
  const week = Array.from({ length: 7 }, (_, day) => dailySeconds(index, day)).reduce((sum, value) => sum + value, 0)
  const lastDays =
    index >= 14
      ? null
      : index === 11
        ? 19
        : index === 13
          ? 9
          : (index % 4) + (presenceOf(index).state === 'ingame' ? 0 : 1)
  return {
    member: person,
    linked: seesAll(guild) || person.id === ME.id || steam ? STEAM.has(person.id) : null,
    steam,
    presence: steam ? presenceOf(index) : null,
    playtimeWeek: steam ? (index === 11 ? 0 : week) : null,
    lastSessionAt: steam && lastDays !== null ? iso(NOW - lastDays * DAY - index * HOUR) : null,
  }
}

// ---------------------------------------------------------------------------
// Routes

export const registerClanRoutes = ({ route, requireGuild, fail, paginate, memberById }: ClanDeps) => {
  const G = '/api/guilds/:g'
  /** Membre du clan : toutes les routes des cycles et des équipes. */
  const clan = (guildId: string, perm?: Perm) => {
    const guild = requireGuild(guildId, perm)
    if (!guild.inGroup) throw fail(403, 'Réservé aux membres du clan.')
    return guild
  }
  const openCycle = (cycleId: string) => {
    const cycle = CYCLES.find((item) => item.id === cycleId && item.closedAt === null)
    if (!cycle) throw fail(404, 'Pas de cycle en cours avec cet identifiant.')
    return cycle
  }
  const findTeam = (teamId: string) => {
    const team = TEAMS.find((item) => item.id === teamId)
    if (!team || !CYCLES.some((cycle) => cycle.id === team.cycleId && cycle.closedAt === null)) {
      throw fail(404, 'Équipe introuvable ou cycle clos.')
    }
    return team
  }
  const manage = (guild: GuildAccess, team: TeamState) => {
    if (team.captain !== ME.id && !guild.perms.includes('equipe.gerer')) {
      throw fail(403, "Seul le capitaine de l'équipe ou le staff peut faire ça.")
    }
  }
  const validTeam = (input: TeamInput, cycleId: string, except?: string) => {
    const name = input.name.trim()
    if (!name || name.length > 32) throw fail(422, "Le nom de l'équipe fait 1 à 32 caractères.")
    if (teamsOf(cycleId).some((team) => team.id !== except && team.name.toLowerCase() === name.toLowerCase())) {
      throw fail(409, `Le nom « ${name} » est déjà pris dans ce cycle.`)
    }
    return name
  }

  route('GET', `${G}/accueil`, (m): Home => {
    const guild = requireGuild(at(m, 1), 'steam.voir')
    const players = MEMBERS.flatMap((person, index) => {
      const steam = visibleSteam(guild, person.id)
      if (!steam || presenceOf(index).state !== 'ingame') return []
      // Comme le bot : l'équipe où il est titulaire, sinon remplaçant.
      const placeIn = (role: TeamRole) =>
        TEAMS.find((item) => item.members.some((place) => place.userId === person.id && place.role === role))
      const team = placeIn('titulaire') ?? placeIn('remplacant')
      return [
        {
          member: person,
          steam,
          since: presenceOf(index).since,
          team: team ? { id: team.id, name: team.name, color: team.color } : null,
          voice: VOICE[index] ?? null,
        },
      ]
    })
    const teams = TEAMS.flatMap((team) => {
      const view = teamView(guild, team)
      const playing = [...view.titulaires, ...view.remplacants].filter((item) => item.inGame)
      if (playing.length === 0) return []
      return [
        {
          cycleId: team.cycleId,
          team: { id: team.id, name: team.name, color: team.color },
          players: playing.map((item) => item.member),
          trioInGame: view.trioInGame,
        },
      ]
    }).toSorted((a, b) => Number(b.trioInGame) - Number(a.trioInGame))
    return {
      now: iso(NOW),
      inGame: players.toSorted((a, b) => a.member.name.localeCompare(b.member.name)),
      cycles: active().map((cycle) => summary(cycle)),
      teams,
    }
  })

  route('GET', `${G}/cycles`, (m, p): Cycles => {
    clan(at(m, 1))
    const archive = CYCLES.filter((cycle) => cycle.closedAt !== null)
      .toSorted((a, b) => (b.closedAt ?? 0) - (a.closedAt ?? 0))
      .map((cycle) => summary(cycle))
    return {
      now: iso(NOW),
      active: active().map((cycle) => summary(cycle)),
      archive: paginate(archive, Number(p.get('page') ?? 1), 20),
      goals: goals(),
      vote: vote(),
    }
  })
  route('GET', `${G}/cycles/:c`, (m): CycleDetail => {
    const guild = clan(at(m, 1))
    const cycle = CYCLES.find((item) => item.id === at(m, 2))
    if (!cycle) throw fail(404, 'Cycle introuvable.')
    const days = Math.max(1, Math.min(7, Math.ceil(((cycle.closedAt ?? NOW) - cycle.openedAt) / DAY)))
    const playtime = MEMBERS.flatMap((person, index) => {
      if (!visibleSteam(guild, person.id)) return []
      const seconds = Array.from({ length: days }, (_, day) => dailySeconds(index, day + cycle.openedAt / DAY)).reduce(
        (sum, value) => sum + value,
        0,
      )
      return seconds > 0 ? [{ member: person, seconds }] : []
    }).toSorted((a, b) => b.seconds - a.seconds)
    return {
      now: iso(NOW),
      cycle: summary(cycle),
      goals: goals(),
      teams: teamsOf(cycle.id).map((team) => teamView(guild, team)),
      playtime,
    }
  })
  route('POST', `${G}/cycles`, (m, _p, body): CycleSummary => {
    clan(at(m, 1), 'cycle.gerer')
    const input = body as CycleOpen
    const serverId = canonicalServer(input.serverId)
    if (!serverId) throw fail(422, 'Identifiant de serveur invalide : écris par exemple « EU-0 1810 ».')
    if (active().some((cycle) => cycle.serverId === serverId)) {
      throw fail(409, `Un cycle est déjà en cours sur ${serverId}.`)
    }
    if (!input.openedAt && !input.wipeAt) throw fail(422, "Indique l'ouverture du serveur ou l'heure du wipe.")
    const openedAt = input.openedAt ? Date.parse(input.openedAt) : Date.parse(input.wipeAt ?? '') - 7 * DAY
    const wipeAt = input.wipeAt ? Date.parse(input.wipeAt) : openedAt + 7 * DAY
    if (Number.isNaN(openedAt) || Number.isNaN(wipeAt) || wipeAt <= openedAt) throw fail(422, 'Heures invalides.')
    const cycle: CycleState = {
      id: `cycle-${nextId()}`,
      serverId,
      serverName: input.serverName?.trim() || null,
      openedAt,
      wipeAt,
      wipeSource: input.wipeAt ? 'manuel' : 'calcul',
      closedAt: null,
    }
    CYCLES.unshift(cycle)
    return summary(cycle)
  })
  route('PUT', `${G}/cycles/:c/wipe`, (m, _p, body) => {
    clan(at(m, 1), 'cycle.gerer')
    const cycle = openCycle(at(m, 2))
    const wipeAt = Date.parse((body as { wipeAt: string }).wipeAt)
    if (Number.isNaN(wipeAt) || wipeAt <= cycle.openedAt) throw fail(422, "Le wipe doit tomber après l'ouverture.")
    cycle.wipeAt = wipeAt
    cycle.wipeSource = 'manuel'
    return summary(cycle)
  })
  route('POST', `${G}/cycles/:c/cloture`, (m) => {
    clan(at(m, 1), 'cycle.gerer')
    const cycle = openCycle(at(m, 2))
    cycle.closedAt = NOW
    // Dernier cycle clos : le vote du prochain serveur repart de zéro.
    if (active().length === 0) PROPOSALS.length = 0
    return summary(cycle)
  })
  route('PUT', `${G}/objectifs/:d`, (m, _p, body): Goal[] => {
    clan(at(m, 1), 'cycle.objectifs')
    const day = Number(at(m, 2))
    if (!Number.isInteger(day) || day < 1 || day > 7) throw fail(422, 'Le jour du cycle va de 1 à 7.')
    const text = (body as { text: string }).text.trim()
    if (text.length > 100) throw fail(422, "L'objectif fait 100 caractères au plus.")
    if (text) GOALS.set(day, text)
    else GOALS.delete(day)
    return goals()
  })
  route('POST', `${G}/propositions`, (m, _p, body) => {
    clan(at(m, 1), 'cycle.voter')
    const input = body as { serverId: string; serverName?: string | null }
    const serverId = canonicalServer(input.serverId)
    if (!serverId) throw fail(422, 'Identifiant de serveur invalide : écris par exemple « EU-0 1810 ».')
    // Comme le bot : un serveur déjà proposé garde sa proposition, et proposer ne vote pas.
    if (!PROPOSALS.some((item) => item.serverId === serverId)) {
      PROPOSALS.push({
        id: `prop-${nextId()}`,
        serverId,
        serverName: input.serverName?.trim() || null,
        voters: new Set(),
      })
    }
    return vote()
  })
  route('PUT', `${G}/propositions/:id/vote`, (m) => {
    clan(at(m, 1), 'cycle.voter')
    const proposal = PROPOSALS.find((item) => item.id === at(m, 2))
    if (!proposal) throw fail(404, 'Proposition introuvable.')
    // La voix quitte la proposition précédente ; voter à nouveau ne change rien.
    for (const item of PROPOSALS) item.voters.delete(ME.id)
    proposal.voters.add(ME.id)
    return vote()
  })

  route('GET', `${G}/cycles/:c/equipes`, (m) => board(clan(at(m, 1)), at(m, 2), fail))
  route('POST', `${G}/cycles/:c/equipes`, (m, _p, body) => {
    const guild = clan(at(m, 1), 'equipe.rejoindre')
    const cycle = openCycle(at(m, 2))
    if (!STEAM.has(ME.id)) throw fail(422, "Lie d'abord ton compte Steam pour t'inscrire.")
    const input = body as TeamInput
    const name = validTeam(input, cycle.id)
    if (
      teamsOf(cycle.id).some((team) => team.members.some((item) => item.userId === ME.id && item.role === 'titulaire'))
    ) {
      throw fail(409, 'Tu es déjà titulaire dans une équipe de ce cycle.')
    }
    leaveReserve(cycle.id, ME.id)
    TEAMS.push({
      id: `team-${nextId()}`,
      cycleId: cycle.id,
      name,
      color: input.color ?? null,
      captain: ME.id,
      members: [{ userId: ME.id, role: 'titulaire' }],
    })
    return board(guild, cycle.id, fail)
  })
  route('POST', `${G}/cycles/:c/reserve`, (m, _p, body) => {
    const guild = clan(at(m, 1), 'equipe.rejoindre')
    const cycle = openCycle(at(m, 2))
    const userId = (body as { userId?: string | null }).userId ?? ME.id
    if (userId !== ME.id && !guild.perms.includes('equipe.gerer')) {
      throw fail(403, 'Inscrire un autre membre : réservé au staff.')
    }
    if (!STEAM.has(memberById(userId).id)) throw fail(422, "Compte Steam non lié : l'inscription attend la liaison.")
    if (
      teamsOf(cycle.id).some((team) => team.members.some((item) => item.userId === userId && item.role === 'titulaire'))
    ) {
      throw fail(409, 'Déjà titulaire dans une équipe de ce cycle : la réserve est pour les membres sans trio.')
    }
    const waiting = RESERVE.get(cycle.id) ?? []
    if (!waiting.includes(userId)) {
      RESERVE.set(cycle.id, [...waiting, userId])
    }
    return board(guild, cycle.id, fail)
  })
  route('DELETE', `${G}/cycles/:c/reserve/:u`, (m) => {
    const guild = clan(at(m, 1), 'equipe.rejoindre')
    const cycle = openCycle(at(m, 2))
    const userId = at(m, 3)
    if (userId !== ME.id && !guild.perms.includes('equipe.gerer')) throw fail(403, 'Réservé au staff.')
    RESERVE.set(
      cycle.id,
      (RESERVE.get(cycle.id) ?? []).filter((id) => id !== userId),
    )
    return board(guild, cycle.id, fail)
  })
  route('POST', `${G}/cycles/:c/completion`, (m) => {
    const guild = clan(at(m, 1), 'equipe.gerer')
    const cycle = openCycle(at(m, 2))
    const reserve = [...(RESERVE.get(cycle.id) ?? [])]
    for (const team of teamsOf(cycle.id)) {
      while (team.members.filter((item) => item.role === 'titulaire').length < 3 && reserve.length > 0) {
        const userId = reserve.shift()
        if (userId) team.members.push({ userId, role: 'titulaire' })
      }
    }
    RESERVE.set(cycle.id, reserve)
    return board(guild, cycle.id, fail)
  })
  route('PATCH', `${G}/equipes/:t`, (m, _p, body) => {
    const guild = clan(at(m, 1), 'equipe.rejoindre')
    const team = findTeam(at(m, 2))
    manage(guild, team)
    const input = body as TeamInput
    team.name = validTeam(input, team.cycleId, team.id)
    team.color = input.color ?? null
    return board(guild, team.cycleId, fail)
  })
  route('DELETE', `${G}/equipes/:t`, (m) => {
    // Comme le bot : supprimer une équipe est réservé au staff, pas au capitaine.
    const guild = clan(at(m, 1), 'equipe.gerer')
    const team = findTeam(at(m, 2))
    TEAMS.splice(TEAMS.indexOf(team), 1)
    return board(guild, team.cycleId, fail)
  })
  route('POST', `${G}/equipes/:t/membres`, (m, _p, body) => {
    const guild = clan(at(m, 1), 'equipe.rejoindre')
    const team = findTeam(at(m, 2))
    const input = body as TeamJoin
    const userId = input.userId ?? ME.id
    if (userId !== ME.id) manage(guild, team)
    if (!STEAM.has(memberById(userId).id)) throw fail(422, "Compte Steam non lié : l'inscription attend la liaison.")
    const others = teamsOf(team.cycleId).filter((item) => item.id !== team.id)
    if (input.role === 'titulaire') {
      const titulaires = team.members.filter((item) => item.role === 'titulaire' && item.userId !== userId)
      if (titulaires.length >= 3) throw fail(409, `${team.name} a déjà ses 3 titulaires : rejoins-la comme remplaçant.`)
      if (others.some((item) => item.members.some((place) => place.userId === userId && place.role === 'titulaire'))) {
        throw fail(409, 'Déjà titulaire dans une autre équipe de ce cycle : quitte-la d’abord.')
      }
    }
    team.members = [...team.members.filter((item) => item.userId !== userId), { userId, role: input.role }]
    if (input.role === 'titulaire') leaveReserve(team.cycleId, userId)
    return board(guild, team.cycleId, fail)
  })
  route('DELETE', `${G}/equipes/:t/membres/:u`, (m) => {
    const guild = clan(at(m, 1), 'equipe.rejoindre')
    const team = findTeam(at(m, 2))
    const userId = at(m, 3)
    if (userId !== ME.id) manage(guild, team)
    team.members = team.members.filter((item) => item.userId !== userId)
    if (team.members.length === 0) TEAMS.splice(TEAMS.indexOf(team), 1)
    else if (team.captain === userId) team.captain = team.members[0]?.userId ?? team.captain
    return board(guild, team.cycleId, fail)
  })
  route('PUT', `${G}/equipes/:t/capitaine`, (m, _p, body) => {
    const guild = clan(at(m, 1), 'equipe.rejoindre')
    const team = findTeam(at(m, 2))
    manage(guild, team)
    const { userId } = body as { userId: string }
    if (!team.members.some((item) => item.userId === userId)) {
      throw fail(422, "Le capitaine doit faire partie de l'équipe.")
    }
    team.captain = userId
    return board(guild, team.cycleId, fail)
  })
  route('POST', `${G}/equipes/:t/reconduction`, (m, _p, body) => {
    const guild = clan(at(m, 1), 'equipe.rejoindre')
    const team = TEAMS.find((item) => item.id === at(m, 2))
    if (!team) throw fail(404, 'Équipe introuvable.')
    manage(guild, team)
    const target = openCycle((body as { cycleId: string }).cycleId)
    const name = validTeam({ name: team.name }, target.id)
    TEAMS.push({
      ...team,
      id: `team-${nextId()}`,
      cycleId: target.id,
      name,
      members: team.members.map((item) => ({ ...item })),
    })
    return board(guild, target.id, fail)
  })

  // Membres.
  route('GET', `${G}/membres`, (m): Members => {
    const guild = requireGuild(at(m, 1), 'steam.voir')
    return {
      items: MEMBERS.map((person, index) => row(guild, person, index)).toSorted((a, b) =>
        a.member.name.localeCompare(b.member.name),
      ),
      staff: seesAll(guild),
    }
  })
  const sheet = (guild: GuildAccess, userId: string): MemberSheet => {
    if (userId !== ME.id && !seesAll(guild)) {
      throw fail(403, 'Fiche des autres membres : réservée aux Lieutenants et au-dessus.')
    }
    const person = memberById(userId)
    const index = indexOf(userId)
    const steam = visibleSteam(guild, userId)
    const today = parisDay(NOW)
    return {
      member: person,
      me: userId === ME.id,
      linked: STEAM.has(userId),
      steam,
      presence: steam ? presenceOf(index) : null,
      slot: SLOTS.get(userId) ?? null,
      teams: TEAMS.filter((team) => active().some((cycle) => cycle.id === team.cycleId)).flatMap((team) => {
        const place = team.members.find((item) => item.userId === userId)
        const cycle = CYCLES.find((item) => item.id === team.cycleId)
        return place && cycle
          ? [
              {
                teamId: team.id,
                cycleId: team.cycleId,
                serverId: cycle.serverId,
                name: team.name,
                color: team.color,
                role: place.role,
                captain: team.captain === userId,
              },
            ]
          : []
      }),
      playtimeByDay: Array.from({ length: 30 }, (_, offset) => ({
        day: addDays(today, offset - 29),
        seconds: steam ? dailySeconds(index, 29 - offset) : 0,
      })),
      // Relevé Steam du matin ; un membre sur quatre a ses détails de jeu privés.
      steamPlaytime: steam
        ? index % 4 === 3
          ? { totalMinutes: null, recentMinutes: null, private: true, checkedAt: iso(Date.now() - 3 * 3_600_000) }
          : {
              totalMinutes: 4000 + index * 1370,
              recentMinutes: 300 + index * 45,
              private: false,
              checkedAt: iso(Date.now() - 3 * 3_600_000),
            }
        : null,
    }
  }
  route('GET', `${G}/membres/:u`, (m) => sheet(requireGuild(at(m, 1)), at(m, 2)))
  route('PUT', `${G}/membres/:u/creneau`, (m, _p, body) => {
    const guild = clan(at(m, 1))
    const userId = at(m, 2)
    if (userId !== ME.id && !guild.perms.includes('equipe.gerer')) {
      throw fail(403, 'Tu ne peux régler que ton propre créneau.')
    }
    const slot = (body as { slot: string }).slot.trim()
    if (slot.length > 40) throw fail(422, 'Le créneau fait 40 caractères au plus.')
    if (slot) SLOTS.set(userId, slot)
    else SLOTS.delete(userId)
    return sheet(guild, userId)
  })
  route('PATCH', `${G}/membres/:u/steam`, (m, _p, body) => {
    const guild = clan(at(m, 1))
    if (at(m, 2) !== ME.id) throw fail(403, 'Seul le propriétaire du compte peut le masquer.')
    const account = STEAM.get(ME.id)
    if (!account) throw fail(422, "Aucun compte Steam lié : lie-le d'abord.")
    account.hidden = (body as { hidden: boolean }).hidden
    return sheet(guild, ME.id)
  })
  route('PUT', `${G}/membres/:u/steam`, (m, _p, body) => {
    const guild = clan(at(m, 1), 'steam.lier_autrui')
    const userId = memberById(at(m, 2)).id
    const profile = (body as { profile: string }).profile.trim()
    const { id } = /(?<id>\d{17})/u.exec(profile)?.groups ?? {}
    if (!id) throw fail(422, 'Profil Steam invalide : colle le lien du profil ou le SteamID64.')
    STEAM.set(userId, {
      steamId: id,
      personaName: null,
      avatarUrl: null,
      profileUrl: `https://steamcommunity.com/profiles/${id}`,
      verified: false,
      hidden: false,
    })
    return sheet(guild, userId)
  })
  route('DELETE', `${G}/membres/:u/steam`, (m) => {
    const guild = clan(at(m, 1))
    const userId = at(m, 2)
    if (userId !== ME.id && !guild.perms.includes('steam.lier_autrui')) throw fail(403, 'Réservé aux Leads.')
    STEAM.delete(userId)
  })

  route('GET', `${G}/carte-chaleur`, (m, p): Heatmap => {
    const guild = requireGuild(at(m, 1), 'steam.voir')
    const days = Number(p.get('jours') ?? 28)
    if (!Number.isInteger(days) || days < 1 || days > 90) throw fail(422, 'La période va de 1 à 90 jours.')
    const counted = MEMBERS.filter((person) => visibleSteam(guild, person.id)).length
    const cells = Array.from({ length: 168 }, (_, slot) => {
      const weekday = Math.floor(slot / 24)
      const hour = slot % 24
      // Soirées et week-end chargés, nuits calmes.
      const evening = hour >= 19 || hour <= 1 ? 1 : hour >= 14 ? 0.45 : hour <= 6 ? 0.03 : 0.15
      const weekend = weekday >= 4 ? 1.35 : 1
      const players = Math.round(Math.min(counted, counted * evening * weekend * (0.55 + random() * 0.3)))
      return { weekday, hour, players, seconds: Math.round(players * (days / 7) * int(1500, 3300)) }
    })
    return { from: iso(NOW - days * DAY), to: iso(NOW), days, cells }
  })
}
