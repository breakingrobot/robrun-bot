// Maquette des cibles de raid : trois cibles du cycle, une archive du wipe. État en mémoire ; règles du bot
// reprises à l'essentiel (fiche corrigée par l'auteur ou `cible.gerer`, cible close en lecture seule, une op
// ouverte à la fois). Les captures ne sont pas servies (images interceptées par le navigateur, pas par `fetch`).

import type {
  CibleInput,
  CibleOpInput,
  CiblesBoard,
  CibleStatus,
  CibleView,
  GuildAccess,
  MemberRef,
  Perm,
} from '@/api/types'
import { checkCible } from '@/lib/cibles'

import { DISTRICTS, placeLabel, resolveDistrict } from './districts'
import type { DistrictHolder } from './districts'
import { ME, member, nextId, NOW } from './fixtures'

type Route = (
  method: string,
  pattern: string,
  handler: (m: string[], p: URLSearchParams, body: unknown) => unknown,
) => void

export type CiblesDeps = {
  route: Route
  requireGuild: (guildId: string, perm?: Perm | 'admin') => GuildAccess
  fail: (status: number, message: string) => Error
}

const HOUR = 3_600_000
const iso = (at: number) => new Date(at).toISOString()
type CibleState = Omit<CibleView, 'mine' | 'canEdit' | 'votes' | 'label'> & { voters: string[]; legacy: number }

/** Emplacement : district nommé (`null` : cible d'avant les districts nommés, numéro `legacy`), colonie. */
type Seed = { name: string; spot: [CibleView['district'], number]; by: MemberRef; hoursAgo: number }

const [ROCK = null, NORD = null] = DISTRICTS

const cible = (
  { name, spot: [district, colony], by, hoursAgo }: Seed,
  extra: Partial<CibleState> = {},
): CibleState => ({
  id: nextId(),
  name,
  district,
  colony,
  legacy: 5,
  clan: null,
  notes: null,
  status: 'reperee',
  serverId: 'EU-12',
  captures: [1],
  opId: null,
  threadUrl: null,
  createdBy: by,
  createdAt: iso(NOW - hoursAgo * HOUR),
  updatedBy: by,
  updatedAt: iso(NOW - hoursAgo * HOUR),
  closedAt: null,
  voters: [],
  ...extra,
})

const CIBLES: CibleState[] = [
  cible(
    { name: 'Entrepôt nord', spot: [ROCK, 12], by: member(2), hoursAgo: 20 },
    {
      clan: '[KRA]',
      notes: 'Deux tourelles côté route, porte blindée.\nPas de lumière après 2 h.',
      captures: [1, 2],
      voters: [member(2).id, member(4).id, member(5).id],
    },
  ),
  cible({ name: 'Ferme isolée', spot: [NORD, 40], by: ME, hoursAgo: 6 }, { status: 'planifiee', voters: [ME.id] }),
  cible({ name: 'Bunker du lac', spot: [ROCK, 3], by: member(6), hoursAgo: 2 }, { status: 'vide' }),
  cible(
    { name: 'Usine', spot: [null, 22], by: member(3), hoursAgo: 24 * 9 },
    {
      status: 'raidee',
      serverId: 'EU-9',
      closedAt: iso(NOW - 24 * 2 * HOUR),
      voters: [member(3).id, ME.id],
    },
  ),
]

/** Cibles, pour le décompte et la fusion des districts. */
export const cibleHolders = (): DistrictHolder[] => CIBLES

const touch = (item: CibleState) => Object.assign(item, { updatedBy: ME, updatedAt: iso(Date.now()) })
const manager = (guild: GuildAccess) => guild.perms.includes('cible.gerer')
const isOpen = (item: CibleState) => item.closedAt === null

const view = (item: CibleState, guild: GuildAccess): CibleView => {
  const { voters, legacy, ...rest } = item
  return {
    ...rest,
    label: placeLabel(item.district, item.colony, legacy),
    votes: voters.length,
    mine: voters.includes(ME.id),
    canEdit: guild.inGroup && isOpen(item) && (item.createdBy.id === ME.id || manager(guild)),
  }
}

const order = (a: CibleState, b: CibleState) =>
  Number(isOpen(b)) - Number(isOpen(a)) || b.voters.length - a.voters.length || b.createdAt.localeCompare(a.createdAt)

export const registerCiblesRoutes = ({ route, requireGuild, fail }: CiblesDeps) => {
  const G = '/api/guilds/:g'
  const find = (raw: string) => {
    const found = CIBLES.find((item) => item.id === decodeURIComponent(raw))
    if (!found) throw fail(404, "Cette cible n'existe pas (ou plus) sur ce serveur.")
    return found
  }
  const editable = (guild: GuildAccess, item: CibleState) => {
    if (!isOpen(item)) throw fail(409, 'Cette cible est close (wipe) : elle reste en lecture seule.')
    if (!view(item, guild).canEdit) {
      throw fail(403, 'Seuls l’auteur de la fiche et les Lieutenants peuvent la modifier.')
    }
  }

  route('GET', `${G}/cibles`, (m): CiblesBoard => {
    const guild = requireGuild(m[1] ?? '', 'cible.voir')
    return {
      cibles: CIBLES.toSorted(order).map((item) => view(item, guild)),
      canManage: manager(guild),
      canCreateOp: guild.inGroup && guild.perms.includes('op.creer'),
    }
  })
  route('PUT', `${G}/cibles/:cible`, (m, _p, body): CibleView => {
    const guild = requireGuild(m[1] ?? '', 'cible.voir')
    const item = find(m[2] ?? '')
    editable(guild, item)
    const input = body as CibleInput
    const checked = checkCible(
      { ...input, tier: input.tier ? String(input.tier) : '', colony: String(input.colony) },
      DISTRICTS,
    )
    if (!checked.ok) throw fail(422, checked.error)
    const { name, district, tier, colony, clan, notes } = checked.value
    const where = district === '' ? null : resolveDistrict(district, tier)
    if (where && !where.ok) throw fail(422, where.error)
    Object.assign(item, { name, colony, clan: clan || null, notes: notes || null })
    if (where) item.district = where.value
    return view(touch(item), guild)
  })
  route('PUT', `${G}/cibles/:cible/statut`, (m, _p, body): CibleView => {
    const guild = requireGuild(m[1] ?? '', 'cible.voir')
    const item = find(m[2] ?? '')
    editable(guild, item)
    item.status = (body as { status: CibleStatus }).status
    return view(touch(item), guild)
  })
  route('PUT', `${G}/cibles/:cible/interet`, (m, _p, body): CibleView => {
    const guild = requireGuild(m[1] ?? '', 'cible.voir')
    const item = find(m[2] ?? '')
    if (!guild.inGroup) throw fail(403, 'Réservé aux membres du clan.')
    if (!isOpen(item)) throw fail(409, 'Cette cible est close (wipe) : elle reste en lecture seule.')
    const others = item.voters.filter((id) => id !== ME.id)
    item.voters = (body as { interested: boolean }).interested ? [...others, ME.id] : others
    return view(item, guild)
  })
  route('POST', `${G}/cibles/:cible/op`, (m, _p, body): CibleView => {
    const guild = requireGuild(m[1] ?? '', 'op.creer')
    const item = find(m[2] ?? '')
    if (!isOpen(item)) throw fail(409, 'Cette cible est close (wipe) : elle reste en lecture seule.')
    if (item.opId !== null) throw fail(409, 'Une op de raid est déjà ouverte sur cette cible.')
    if (!/^\d{1,2}:\d{2}$/u.test((body as CibleOpInput).time)) throw fail(422, 'Heure illisible : HH:MM attendu.')
    Object.assign(item, { opId: nextId(), status: 'planifiee' })
    return view(touch(item), guild)
  })
}
