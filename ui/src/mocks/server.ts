// Faux serveur de l'API (`VITE_MOCK=1`) : répond à toutes les routes du contrat, écritures gardées en mémoire.
// Scénarios de connexion : `?mock=anon` (pas connecté), `?mock=aucun` (aucun accès), `?mock=membre`
// (simple membre), `?mock=admin` (par défaut) ; le choix est mémorisé dans sessionStorage.

import type {
  ConfigStatus,
  GuildAccess,
  JournalResponse,
  Level,
  Me,
  MemberRef,
  Page,
  Perm,
  PermissionsUpdate,
  TicketLog,
  TicketStats,
  TicketsResponse,
} from '@/api/types'
import type { GuildHealth } from '@/api/types-site'

import { registerAnnoncesRoutes } from './annonces'
import { registerBonsPlansRoutes } from './bonsplans'
import { cibleHolders, registerCiblesRoutes } from './cibles'
import { registerClanRoutes } from './clan'
import { registerClansRoutes } from './clans'
import { registerDistrictsRoutes } from './districts'
import { registerEncyclopedieRoutes } from './encyclopedie'
import {
  ACTIONS,
  GUILDS,
  JOURNAL,
  JOURNAL_ACTIONS,
  ME,
  MEMBERS,
  NOW,
  permissionLevels,
  permissionRoles,
  permissionsResponse,
  TICKETS,
  ticketLogEntries,
} from './fixtures'
import { registerInfosRoutes } from './infos'
import { registerMatesRoutes } from './mates'
import { registerMinuteursRoutes } from './minuteurs'
import { registerNotificationsRoutes } from './notifications'
import { registerOpsRoutes } from './ops'
import { registerPublicPageRoutes } from './page-publique'
import { raidBaseHolders, registerRaidRoutes } from './raid'
import { registerWelcomeRoutes } from './reglages-accueil'
import { registerSanctionRoutes } from './sanctions'
import { registerStatsRoutes } from './stats'

class HttpError extends Error {
  readonly status: number

  constructor(status: number, message: string) {
    super(message)
    this.name = 'HttpError'
    this.status = status
  }
}

type Scenario = 'admin' | 'membre' | 'aucun' | 'anon'

const valid = (value: string | null): value is Scenario =>
  value === 'admin' || value === 'membre' || value === 'aucun' || value === 'anon'

const scenario = (): Scenario => {
  const fromUrl = new URL(globalThis.location.href).searchParams.get('mock')
  try {
    if (valid(fromUrl)) sessionStorage.setItem('mock', fromUrl)
    const stored = sessionStorage.getItem('mock')
    if (valid(stored)) return stored
  } catch {
    if (valid(fromUrl)) return fromUrl
  }
  return 'admin'
}

/** Simple Soldat : voir, voter, rejoindre une équipe, ouvrir un vocal. */
const MEMBER_PERMS: Perm[] = ['steam.voir', 'cycle.voter', 'equipe.rejoindre', 'vocal.creer', 'op.repondre']

const guildsFor = (current: Scenario): GuildAccess[] => {
  if (current === 'aucun' || current === 'anon') return []
  if (current === 'membre') return GUILDS.map((guild) => ({ ...guild, isAdmin: false, perms: MEMBER_PERMS }))
  return GUILDS
}

const me = (): Me => {
  const current = scenario()
  return {
    user: current === 'anon' ? null : { id: ME.id, name: ME.name, avatarUrl: null },
    loginEnabled: true,
    // En maquette, « se connecter » bascule sur le scénario administrateur.
    loginUrl: '/?mock=admin',
    tickets: current === 'admin',
    guilds: guildsFor(current),
  }
}

const requireGuild = (guildId: string, perm?: Perm | 'admin'): GuildAccess => {
  const current = scenario()
  if (current === 'anon') throw new HttpError(401, 'Connexion requise.')
  const guild = guildsFor(current).find((item) => item.id === guildId)
  if (!guild) throw new HttpError(404, 'Serveur introuvable.')
  if (perm === 'admin' ? !guild.isAdmin : perm && !guild.perms.includes(perm)) {
    throw new HttpError(403, "Votre rôle ne permet pas d'accéder à cette page.")
  }
  return guild
}

const paginate = <T>(items: T[], page: number, pageSize = 25): Page<T> => {
  const safe = Math.max(1, page)
  return { items: items.slice((safe - 1) * pageSize, safe * pageSize), total: items.length, page: safe, pageSize }
}

const memberById = (id: string): MemberRef => {
  const found = MEMBERS.find((item) => item.id === id)
  if (!found) throw new HttpError(404, 'Membre introuvable sur ce serveur.')
  return found
}

const ticketStats = (): TicketStats => ({
  open: 4,
  opened: 41,
  closed: 38,
  unanswered: 1,
  medianFirstResponse: '12 min',
  staff: [
    { name: 'Marco', replies: 64, tickets: 22, claims: 14, firstResponses: 15, averageFirstResponse: '9 min' },
    { name: 'Inès', replies: 51, tickets: 19, claims: 11, firstResponses: 12, averageFirstResponse: '14 min' },
    { name: 'Hugo', replies: 23, tickets: 9, claims: 5, firstResponses: 6, averageFirstResponse: '31 min' },
    { name: 'Sacha', replies: 7, tickets: 4, claims: 1, firstResponses: 2, averageFirstResponse: null },
  ],
})

// ---------------------------------------------------------------------------
// Configuration

const config = (): ConfigStatus => ({
  modules: [
    {
      key: 'cycle',
      label: 'Cycles',
      status: 'ok',
      checks: [
        { label: 'Salon du panneau « Serveur du clan »', ok: true, detail: '#serveur-du-clan', fix: null },
        { label: 'Salon des annonces du wipe', ok: true, detail: '#annonces-wipe', fix: null },
      ],
    },
    {
      key: 'steam',
      label: 'Steam',
      status: 'incomplete',
      checks: [
        { label: 'Clé Steam', ok: true, detail: null, fix: null },
        { label: 'Panneau « Qui est en jeu »', ok: true, detail: '#qui-est-en-jeu', fix: null },
        {
          label: 'Panneau « Lier ton compte Steam »',
          ok: false,
          detail: 'Aucun salon réglé.',
          fix: '/config steam salon_liaison:#…',
        },
      ],
    },
    {
      key: 'equipes',
      label: 'Équipes',
      status: 'ok',
      checks: [
        { label: 'Salon du panneau des équipes', ok: true, detail: '#equipes', fix: null },
        { label: "Catégorie des vocaux d'équipe", ok: true, detail: "Vocaux d'équipe", fix: null },
      ],
    },
    {
      key: 'vocaux',
      label: 'Vocaux à la demande',
      status: 'off',
      checks: [{ label: "Salon d'entrée", ok: false, detail: 'Module non utilisé.', fix: '/config vocal entree:#…' }],
    },
    {
      key: 'permissions',
      label: 'Rangs',
      status: permissionRoles.memberRoleId === null ? 'incomplete' : 'ok',
      checks: [
        {
          label: 'Rôle Soldat',
          ok: permissionRoles.memberRoleId !== null,
          detail: null,
          fix: '/config permission role_membre:@…',
        },
      ],
    },
  ],
})

// ---------------------------------------------------------------------------
// Routeur

type Handler = (match: string[], params: URLSearchParams, body: unknown) => unknown

const routes: [string, RegExp, Handler][] = []
const route = (method: string, pattern: string, handler: Handler) => {
  routes.push([method, new RegExp(`^${pattern.replaceAll(/:[a-zA-Z]+/gu, '([^/]+)')}$`, 'u'), handler])
}

const G = '/api/guilds/:g'
const at = (match: string[], index: number) => decodeURIComponent(match[index] ?? '')

route('GET', '/api/me', () => me())
route('GET', `${G}/journal`, (m, p): JournalResponse => {
  requireGuild(at(m, 1), 'site.journal')
  const action = p.get('action')
  const list = JOURNAL.filter((entry) => !action || entry.action === action)
  return { actions: JOURNAL_ACTIONS, list: paginate(list, Number(p.get('page') ?? 1), 20) }
})
route('GET', `${G}/permissions`, (m) => (requireGuild(at(m, 1), 'admin'), permissionsResponse()))
route('PUT', `${G}/permissions`, (m, _p, body) => {
  requireGuild(at(m, 1), 'admin')
  const input = body as PermissionsUpdate
  if (input.memberRoleId !== undefined) permissionRoles.memberRoleId = input.memberRoleId
  for (const [key, level] of Object.entries(input.levels ?? {}) as [Perm, Level | null][]) {
    if (!ACTIONS.some((action) => action.key === key)) throw new HttpError(422, `Action inconnue : ${key}`)
    if (level === null) permissionLevels.delete(key)
    else permissionLevels.set(key, level)
  }
  return permissionsResponse()
})
route('GET', `${G}/config`, (m) => (requireGuild(at(m, 1), 'admin'), config()))
route('GET', '/api/tickets', (_m, p): TicketsResponse => {
  if (scenario() !== 'admin') throw new HttpError(403, 'Réservé au staff des tickets.')
  const q = (p.get('q') ?? '').toLowerCase().replace(/^#/u, '')
  const status = (p.get('status') ?? '').toUpperCase()
  const list = TICKETS.filter(
    (ticket) =>
      (!q || ticket.user.name.toLowerCase().includes(q) || String(ticket.number) === q || ticket.user.id === q) &&
      (!status || ticket.status === status),
  )
  return paginate(list, Number(p.get('page') ?? 1), 25)
})
route('GET', '/api/tickets/staff', () => {
  if (scenario() !== 'admin') throw new HttpError(403, 'Réservé au staff des tickets.')
  return ticketStats()
})
route('GET', '/api/logs/:id', (m): TicketLog => {
  const ticket = TICKETS.find((item) => item.id === at(m, 1)) ?? TICKETS[6]
  if (!ticket) throw new HttpError(404, 'Ticket introuvable.')
  const entries = ticketLogEntries(ticket.openedAt)
  return {
    number: ticket.number,
    user: { id: '106391128718245888', name: 'Elodie' },
    status: ticket.status,
    openedAt: ticket.openedAt,
    counts: {
      fromUser: entries.filter((entry) => entry.kind === 'user').length,
      toUser: entries.filter((entry) => entry.kind === 'staff').length,
      internal: entries.filter((entry) => entry.kind === 'internal').length,
    },
    rawUrl: `/logs/${at(m, 1)}?raw=1`,
    entries,
  }
})

const daysBefore = (days: number) => new Date(NOW - days * 86_400_000).toISOString()

route('GET', `${G}/health`, (m): GuildHealth => {
  requireGuild(at(m, 1), 'admin')
  const last = daysBefore
  return {
    version: '2.0.0',
    commit: '82a4b2b0c1d2',
    startedAt: last(3.2),
    uptimeSeconds: Math.round(3.2 * 86_400),
    databaseBytes: 18_874_368,
    messageContent: true,
    shards: [{ id: 0, connected: true, latencyMs: 74, seenAt: last(0.0003) }],
    global: true,
    errors: [
      {
        at: last(0.05),
        level: 'WARN',
        target: 'bot_discord::modules::steam::poll',
        message: 'steam : lecture des présences impossible : Response error: status code 429',
      },
      {
        at: last(1.4),
        level: 'ERROR',
        target: 'bot_discord::web::api',
        message: "erreur de l'API : database is locked",
      },
    ],
  }
})

// Accueil en direct, cycles, équipes, membres, carte de chaleur : clan.ts.
registerClanRoutes({
  route,
  requireGuild,
  fail: (status, message) => new HttpError(status, message),
  paginate,
  memberById,
})

// Ops, réponses, absences, assiduité : ops.ts.
registerOpsRoutes({ route, requireGuild, fail: (status, message) => new HttpError(status, message) })
// Alerte raid : raid.ts.
registerRaidRoutes({ route, requireGuild, fail: (status, message) => new HttpError(status, message) })
// Cibles de raid : cibles.ts.
registerCiblesRoutes({ route, requireGuild, fail: (status, message) => new HttpError(status, message) })
// Clans adverses : clans.ts.
registerClansRoutes({ route, requireGuild, fail: (status, message) => new HttpError(status, message) })
// Minuteurs : minuteurs.ts.
registerMinuteursRoutes({ route, requireGuild, fail: (status, message) => new HttpError(status, message) })
// Recherche de mates : mates.ts.
registerMatesRoutes({ route, requireGuild, fail: (status, message) => new HttpError(status, message) })
// Notifications personnelles : notifications.ts.
registerNotificationsRoutes({ route, requireGuild, fail: (status, message) => new HttpError(status, message) })
// Sanctions : sanctions.ts.
registerSanctionRoutes({ route, requireGuild, fail: (status, message) => new HttpError(status, message) })
// Encyclopédie : encyclopedie.ts.
registerEncyclopedieRoutes({ route, requireGuild, fail: (status, message) => new HttpError(status, message) })
// Bons plans : bonsplans.ts.
registerBonsPlansRoutes({ route, requireGuild, fail: (status, message) => new HttpError(status, message) })
// Annonces Steam : annonces.ts.
registerAnnoncesRoutes({ route, requireGuild, fail: (status, message) => new HttpError(status, message) })
// Classements : stats.ts.
registerStatsRoutes({ route, requireGuild, fail: (status, message) => new HttpError(status, message) })
// Page publique du clan : page-publique.ts.
registerPublicPageRoutes({ route, requireGuild, fail: (status, message) => new HttpError(status, message) })
// Réglages de l'accueil : reglages-accueil.ts.
registerWelcomeRoutes({ route, requireGuild, fail: (status, message) => new HttpError(status, message) })
// Panneaux d'information : infos.ts.
registerInfosRoutes({ route, requireGuild, fail: (status, message) => new HttpError(status, message) })
// Districts nommés : districts.ts (référentiel partagé par les bases et les cibles).
registerDistrictsRoutes({
  route,
  requireGuild,
  fail: (status, message) => new HttpError(status, message),
  bases: raidBaseHolders,
  cibles: cibleHolders,
})

const delay = (ms: number) =>
  // oxlint-disable-next-line promise/avoid-new -- seule façon d'attendre un minuteur
  new Promise<void>((resolve) => {
    globalThis.setTimeout(resolve, ms)
  })

export const mockFetch = async (input: string, init: RequestInit): Promise<Response> => {
  const url = new URL(input, globalThis.location.origin)
  const method = (init.method ?? 'GET').toUpperCase()
  const body: unknown = typeof init.body === 'string' ? JSON.parse(init.body) : undefined
  // Latence simulée.
  await delay(120 + Math.random() * 250)
  if (method !== 'GET' && new Headers(init.headers).get('X-Requested-With') !== 'fetch') {
    return Response.json({ error: 'En-tête X-Requested-With manquant.' }, { status: 400 })
  }
  for (const [routeMethod, pattern, handler] of routes) {
    const match = pattern.exec(url.pathname)
    if (!match || routeMethod !== method) continue
    try {
      const result = handler([...match], url.searchParams, body)
      if (result === undefined) return new Response(null, { status: 204 })
      if (typeof result === 'string') return new Response(result, { headers: { 'Content-Type': 'text/csv' } })
      return Response.json(result)
    } catch (error) {
      if (error instanceof HttpError) {
        const payload =
          error.status === 401 ? { error: error.message, loginUrl: '/?mock=admin' } : { error: error.message }
        return Response.json(payload, { status: error.status })
      }
      throw error
    }
  }
  return Response.json({ error: 'Route inconnue de la maquette.' }, { status: 404 })
}
