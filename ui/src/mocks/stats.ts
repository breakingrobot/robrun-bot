// Maquette des classements : un cycle en cours, un cycle clos, tous les temps. Chiffres fixes ; la
// déclaration des années de prison est gardée en mémoire avec les mêmes bornes que le bot.

import type {
  GuildAccess,
  JailDeclare,
  JailDeclared,
  MemberRef,
  Perm,
  StatsBoardView,
  StatsCategory,
  StatsCycle,
  StatsResponse,
} from '@/api/types'
import { checkYears } from '@/lib/stats'

import { ME, member, NOW } from './fixtures'

type Route = (
  method: string,
  pattern: string,
  handler: (m: string[], p: URLSearchParams, body: unknown) => unknown,
) => void

export type StatsDeps = {
  route: Route
  requireGuild: (guildId: string, perm?: Perm | 'admin') => GuildAccess
  fail: (status: number, message: string) => Error
}

const DAY = 86_400_000
const iso = (at: number) => new Date(at).toISOString()

const CYCLES: StatsCycle[] = [
  { id: 'cycle-1810', label: 'Cycle EU-0 1810 · Burning Peak', openedAt: iso(NOW - 2 * DAY), active: true },
  { id: 'cycle-1700', label: 'Cycle EU-0 1700 · Dust Bowl', openedAt: iso(NOW - 9 * DAY), active: false },
]

const CLAN: MemberRef[] = [ME, member(1), member(2), member(3), member(4)]

const LABELS: Record<StatsCategory, string> = {
  temps_de_jeu: 'Temps de jeu',
  assiduite: 'Assiduité aux ops',
  defenses: 'Défenses rejointes',
  reactivite: 'Temps de réponse aux alertes',
  prison: 'Années de prison',
  temps_steam: 'Temps total Steam',
}

const hours = (seconds: number) =>
  `${Math.floor(seconds / 3600)} h ${String(Math.floor((seconds % 3600) / 60)).padStart(2, '0')} min`
const plural = (n: number, one: string, many: string) => `${n} ${n > 1 ? many : one}`
const DISPLAY: Record<StatsCategory, (value: number) => string> = {
  temps_de_jeu: hours,
  assiduite: (n) => plural(n, 'op', 'ops'),
  defenses: (n) => plural(n, 'défense', 'défenses'),
  reactivite: (n) => (n < 60 ? `${n} s` : `${Math.floor(n / 60)} min ${String(n % 60).padStart(2, '0')} s`),
  prison: (n) => plural(n, 'an', 'ans'),
  temps_steam: hours,
}

/** Chiffres par membre (index dans CLAN) et par période : multiplicateur des valeurs de base. */
const BASE: Record<StatsCategory, number[]> = {
  temps_de_jeu: [41_400, 52_200, 30_600, 12_000, 0],
  assiduite: [4, 5, 3, 1, 0],
  defenses: [3, 2, 4, 0, 1],
  reactivite: [42, 75, 38, 0, 0],
  prison: [40, 25, 0, 12, 0],
  // Relevé Steam : le même quelle que soit la période ; le 3ᵉ a ses détails de jeu privés.
  temps_steam: [1_123_200, 2_469_600, 0, 345_600, 72_000],
}

/** Années déclarées en mémoire : cycle → membre → années. */
const declared = new Map<string, Map<string, number>>([
  [
    'cycle-1810',
    new Map([
      [ME.id, 40],
      [member(1).id, 25],
    ]),
  ],
])

const board = (category: StatsCategory, factor: number, cycleId: string | null): StatsBoardView => {
  const lowerIsBetter = category === 'reactivite'
  const values = CLAN.map((who, index) => {
    if (category === 'prison') {
      const years = cycleId
        ? (declared.get(cycleId)?.get(who.id) ?? 0)
        : [...declared.values()].reduce((sum, map) => sum + (map.get(who.id) ?? 0), 0)
      return { member: who, value: years }
    }
    const base = BASE[category][index] ?? 0
    if (category === 'temps_steam') return { member: who, value: base }
    return { member: who, value: lowerIsBetter ? base : base * factor }
  })
    .filter((line) => line.value > 0)
    .toSorted(
      (a, b) => (lowerIsBetter ? a.value - b.value : b.value - a.value) || a.member.id.localeCompare(b.member.id),
    )
  // Ex æquo : même rang que le précédent (1, 1, 3), comme le bot.
  const lines: StatsBoardView['lines'] = []
  for (const [index, line] of values.entries()) {
    const previous = lines.at(-1)
    const rank = previous && previous.value === line.value ? previous.rank : index + 1
    lines.push({ rank, member: line.member, value: line.value, display: DISPLAY[category](line.value) })
  }
  return { category, label: LABELS[category], lowerIsBetter, lines }
}

const TITLES: Record<StatsCategory, string> = {
  temps_de_jeu: 'Pilier du serveur',
  assiduite: 'Toujours présent',
  defenses: 'Rempart',
  reactivite: 'Éclair',
  prison: 'Taulard',
  temps_steam: '',
}

export const registerStatsRoutes = ({ route, requireGuild, fail }: StatsDeps) => {
  const G = '/api/guilds/:g'
  route('GET', `${G}/stats`, (m, params): StatsResponse => {
    const guild = requireGuild(m[1] ?? '', 'stats.voir')
    const wanted = params.get('cycle')
    const cycle = wanted === 'tout' ? null : (CYCLES.find((c) => c.id === (wanted ?? 'cycle-1810')) ?? null)
    if (wanted && wanted !== 'tout' && !cycle) throw fail(404, "Ce cycle n'existe pas sur ce serveur.")
    const factor = cycle === null ? 4 : cycle.active ? 1 : 2
    const categories = Object.keys(LABELS) as StatsCategory[]
    const boards = categories.map((category) => board(category, factor, cycle?.id ?? null))
    const canManage = guild.perms.includes('stats.gerer')
    return {
      cycleId: cycle?.id ?? null,
      label: cycle?.label ?? 'Tous les temps',
      from: cycle?.openedAt ?? null,
      to: iso(NOW),
      cycles: CYCLES,
      boards,
      awards: cycle
        ? boards.flatMap((item) => {
            const first = item.lines.filter((line) => line.rank === 1)
            const [top] = first
            // Le temps relevé sur Steam ne fait pas de distinction, comme le bot.
            if (!top || item.category === 'temps_steam') return []
            return [
              {
                category: item.category,
                title: TITLES[item.category],
                members: first.map((l) => l.member),
                display: top.display,
              },
            ]
          })
        : [],
      awardsFinal: cycle !== null && !cycle.active,
      collective: { opsWon: 3 * factor, opsLost: factor, alertsRepelled: 2 * factor, alertsRaided: 1, falseAlarms: 1 },
      jail: cycle ? { cycleId: cycle.id, years: declared.get(cycle.id)?.get(ME.id) ?? null, open: cycle.active } : null,
      canDeclare: guild.perms.includes('stats.declarer') && guild.inGroup,
      canManage,
      clanMembers: canManage ? CLAN.toSorted((a, b) => a.name.localeCompare(b.name)) : [],
      minDefensesForSpeed: 2,
    }
  })
  route('PUT', `${G}/stats/prison`, (m, _p, body): JailDeclared => {
    const guild = requireGuild(m[1] ?? '', 'stats.declarer')
    const input = body as JailDeclare
    const checked = checkYears(String(input.years))
    if ('error' in checked) throw fail(422, checked.error)
    const cycle = CYCLES.find((c) => c.id === input.cycleId)
    if (!cycle) throw fail(404, "Ce cycle n'existe pas sur ce serveur.")
    const userId = input.userId ?? ME.id
    if (userId !== ME.id && !guild.perms.includes('stats.gerer')) {
      throw fail(403, 'Corriger la déclaration d’un autre membre est réservé aux lieutenants et leads.')
    }
    const years = declared.get(cycle.id) ?? new Map<string, number>()
    if (checked.years === 0) years.delete(userId)
    else years.set(userId, checked.years)
    declared.set(cycle.id, years)
    return { cycleId: cycle.id, userId, years: checked.years }
  })
}
