// Maquette de la recherche de mates : une recherche ouverte, un groupe formé, historique, abonnements. État en
// mémoire ; règles du bot reprises à l'essentiel (une recherche en cours à la fois, clôture par le lanceur ou le staff).

import type {
  GuildAccess,
  MatesActivity,
  MatesBoard,
  MatesSearchCreate,
  MatesSearchView,
  MemberRef,
  Perm,
} from '@/api/types'
import { checkSearch, placesLeft, toggleCode } from '@/lib/mates'

import { ME, member, nextId, NOW } from './fixtures'

type Route = (
  method: string,
  pattern: string,
  handler: (m: string[], p: URLSearchParams, body: unknown) => unknown,
) => void

export type MatesDeps = {
  route: Route
  requireGuild: (guildId: string, perm?: Perm | 'admin') => GuildAccess
  fail: (status: number, message: string) => Error
}

const MINUTE = 60_000
const iso = (at: number) => new Date(at).toISOString()

const ACTIVITIES: MatesActivity[] = [
  { code: 'braquage', label: 'Braquage', emoji: '💰', size: 3 },
  { code: 'ville', label: 'Virée en ville et revente', emoji: '🏙️', size: 3 },
  { code: 'raid', label: 'Raid de base', emoji: '🧨', size: 3 },
  { code: 'cargo', label: 'Ouverture de cargo', emoji: '📦', size: 3 },
  { code: 'production', label: 'Culture et labo', emoji: '🌿', size: 2 },
  { code: 'libre', label: 'Jouer ensemble', emoji: '🎮', size: 3 },
]

type SearchState = Omit<MatesSearchView, 'mine' | 'canJoin' | 'canLeave' | 'canClose' | 'status'>

const searchOf = (code: string, host: MemberRef, createdAt: number, size?: number): SearchState => {
  const activity = ACTIVITIES.find((item) => item.code === code) ?? ACTIVITIES[0]
  return {
    id: nextId(),
    activity: activity?.code ?? code,
    title: `${activity?.emoji} ${activity?.label}`,
    size: size ?? activity?.size ?? 3,
    note: null,
    host,
    members: [host],
    createdAt: iso(createdAt),
    expiresAt: iso(createdAt + 60 * MINUTE),
    filledAt: null,
    voiceChannelId: null,
    messageUrl: null,
    closedAt: null,
    closedBy: null,
  }
}

const SEARCHES: SearchState[] = [
  { ...searchOf('braquage', member(2), NOW - 12 * MINUTE), note: 'Banque, ramenez des perceuses' },
  {
    ...searchOf('cargo', member(4), NOW - 40 * MINUTE),
    members: [member(4), member(5), member(1)],
    filledAt: iso(NOW - 20 * MINUTE),
    voiceChannelId: '900',
  },
  {
    ...searchOf('ville', member(3), NOW - 26 * 60 * MINUTE),
    members: [member(3), ME, member(2)],
    filledAt: iso(NOW - 25 * 60 * MINUTE),
    closedAt: iso(NOW - 22 * 60 * MINUTE),
  },
  { ...searchOf('raid', member(5), NOW - 50 * 60 * MINUTE), closedAt: iso(NOW - 49 * 60 * MINUTE) },
]

let subscriptions: string[] = ['braquage']

const manager = (guild: GuildAccess) => guild.perms.includes('mates.gerer')
const byRecent = (a: SearchState, b: SearchState) => b.createdAt.localeCompare(a.createdAt)
const searching = (s: SearchState) => s.closedAt === null && s.filledAt === null
const mineOf = (s: SearchState) => s.members.some((m) => m.id === ME.id)
const current = () => SEARCHES.find((s) => searching(s) && mineOf(s))

const statusOf = (search: SearchState): MatesSearchView['status'] => {
  if (search.closedAt) return 'close'
  return search.filledAt ? 'complete' : 'ouverte'
}

const view = (search: SearchState, guild: GuildAccess): MatesSearchView => {
  const mine = mineOf(search)
  const free = current() === undefined || current()?.id === search.id
  return {
    ...search,
    status: statusOf(search),
    mine,
    canJoin: searching(search) && !mine && placesLeft(search) > 0 && free,
    canLeave: searching(search) && mine && search.host.id !== ME.id,
    canClose: search.closedAt === null && (search.host.id === ME.id || manager(guild)),
  }
}

export const registerMatesRoutes = ({ route, requireGuild, fail }: MatesDeps) => {
  const G = '/api/guilds/:g'
  const find = (id: string) => {
    const search = SEARCHES.find((item) => item.id === decodeURIComponent(id))
    if (!search) throw fail(404, "Cette recherche n'existe pas (ou plus) sur ce serveur.")
    return search
  }
  route('GET', `${G}/mates`, (m): MatesBoard => {
    const guild = requireGuild(m[1] ?? '', 'mates.chercher')
    return {
      activities: ACTIVITIES,
      groupMin: 2,
      groupMax: 3,
      active: SEARCHES.filter((s) => s.closedAt === null)
        .toSorted(byRecent)
        .map((s) => view(s, guild)),
      history: SEARCHES.filter((s) => s.closedAt !== null)
        .toSorted(byRecent)
        .map((s) => view(s, guild)),
      mySearchId: current()?.id ?? null,
      subscriptions,
      suggestions: [member(6), member(7)],
      canManage: manager(guild),
    }
  })
  route('POST', `${G}/mates/recherches`, (m, _p, body): MatesSearchView => {
    const guild = requireGuild(m[1] ?? '', 'mates.chercher')
    const input = body as MatesSearchCreate
    const draft = {
      activity: input.activity,
      size: input.size === null || input.size === undefined ? '' : String(input.size),
      note: input.note ?? '',
    }
    const checked = checkSearch(draft, ACTIVITIES, 2, 3)
    if (!checked.ok) throw fail(422, checked.error)
    if (current()) {
      throw fail(409, 'Tu es déjà dans une recherche en cours : attends qu’elle se remplisse ou quitte-la.')
    }
    const search = {
      ...searchOf(checked.value.activity, ME, Date.now(), checked.value.size ?? undefined),
      note: checked.value.note ?? null,
    }
    SEARCHES.push(search)
    return view(search, guild)
  })
  route('PUT', `${G}/mates/recherches/:search/place`, (m): MatesSearchView => {
    const guild = requireGuild(m[1] ?? '', 'mates.chercher')
    const search = find(m[2] ?? '')
    if (!view(search, guild).canJoin) throw fail(409, 'Ce groupe est déjà complet, ou tu es déjà dans une recherche.')
    search.members = [...search.members, ME]
    if (placesLeft(search) === 0) search.filledAt = iso(Date.now())
    return view(search, guild)
  })
  route('DELETE', `${G}/mates/recherches/:search/place`, (m): MatesSearchView => {
    const guild = requireGuild(m[1] ?? '', 'mates.chercher')
    const search = find(m[2] ?? '')
    if (!view(search, guild).canLeave) throw fail(409, 'Tu n’es pas dans ce groupe.')
    search.members = search.members.filter((item) => item.id !== ME.id)
    return view(search, guild)
  })
  route('POST', `${G}/mates/recherches/:search/cloture`, (m): MatesSearchView => {
    const guild = requireGuild(m[1] ?? '', 'mates.chercher')
    const search = find(m[2] ?? '')
    if (search.closedAt !== null) throw fail(409, 'Cette recherche est déjà close.')
    if (!view(search, guild).canClose) {
      throw fail(403, 'Seuls la personne qui a lancé la recherche ou un Lieutenant peuvent la clore.')
    }
    Object.assign(search, { closedAt: iso(Date.now()), closedBy: ME })
    return view(search, guild)
  })
  route('PUT', `${G}/mates/abonnements`, (m, _p, body) => {
    requireGuild(m[1] ?? '', 'mates.chercher')
    const wanted = (body as { activities: string[] }).activities
    if (wanted.some((code) => !ACTIVITIES.some((a) => a.code === code))) throw fail(422, 'Activité inconnue.')
    subscriptions = wanted.reduce<string[]>((list, code) => (list.includes(code) ? list : toggleCode(list, code)), [])
    return { activities: subscriptions }
  })
}
