// Maquette des clans adverses : quelques fiches, notes et affrontements en mémoire ; règles du bot reprises à
// l'essentiel (nom et tag uniques, statut fixé par les Leads, date jamais future).

import type {
  ClanBoard,
  ClanClashInput,
  ClanClashView,
  ClanDetailView,
  ClanEdit,
  ClanInput,
  ClanNoteView,
  ClanStatus,
  ClanStatusInput,
  ClanTally,
  ClanView,
  GuildAccess,
  Perm,
} from '@/api/types'
import { checkClan, checkClash, NOTE_MAX } from '@/lib/clans'

import { ME, member, nextId, NOW } from './fixtures'

type Route = (
  method: string,
  pattern: string,
  handler: (m: string[], p: URLSearchParams, body: unknown) => unknown,
) => void

export type ClansDeps = {
  route: Route
  requireGuild: (guildId: string, perm?: Perm | 'admin') => GuildAccess
  fail: (status: number, message: string) => Error
}

const DAY = 24 * 60 * 60_000
const iso = (at: number) => new Date(at).toISOString()

type ClanState = { clan: ClanView; notes: ClanNoteView[]; clashes: ClanClashView[] }

const clanOf = (name: string, tag: string | null, status: ClanStatus, ago: number): ClanView => ({
  id: nextId(),
  name,
  tag,
  status,
  statusChangedAt: iso(NOW - ago * DAY),
  createdBy: member(3),
  createdAt: iso(NOW - (ago + 3) * DAY),
  updatedBy: member(3),
  updatedAt: iso(NOW - ago * DAY),
})

const clash = (
  source: ClanClashView['source'],
  [ago, outcome]: [number, ClanClashView['outcome']],
  title: string,
  note: string | null,
): ClanClashView => ({
  source,
  sourceId: nextId(),
  at: iso(NOW - ago * DAY),
  outcome,
  title,
  note,
})

const CLANS: ClanState[] = [
  {
    clan: clanOf('Les Krakens', 'KRA', 'hostile', 4),
    notes: [
      {
        id: nextId(),
        body: 'Base repérée district 3, colonie 40. Ils raident vers 22 h.',
        author: member(3),
        createdAt: iso(NOW - DAY),
      },
      {
        id: nextId(),
        body: 'Trio solide, évitez les 3v3 contre eux au commerce.',
        author: member(4),
        createdAt: iso(NOW - 3 * DAY),
      },
    ],
    clashes: [
      clash('alerte', [2, 'victoire'], 'Raid sur la base de Alpha', 'Attaquant : [KRA]'),
      clash('op', [3, 'defaite'], '🏪 Conflit de commerce D5', 'Perdu contre [KRA] en 6v6'),
      clash('manuel', [6, 'nul'], 'Affrontement noté par le staff', 'Escarmouche au cargo'),
    ],
  },
  { clan: clanOf('Les Rats du Port', 'RAT', 'treve', 2), notes: [], clashes: [] },
  { clan: clanOf('Nordiques', null, 'neutre', 8), notes: [], clashes: [] },
  {
    clan: clanOf('Coalition Sud', 'CSUD', 'allie', 10),
    notes: [
      {
        id: nextId(),
        body: 'Alliance jusqu’au wipe : pas de raid entre nous.',
        author: member(2),
        createdAt: iso(NOW - 10 * DAY),
      },
    ],
    clashes: [],
  },
]

const tally = (clashes: ClanClashView[]): ClanTally => ({
  victories: clashes.filter((c) => c.outcome === 'victoire').length,
  defeats: clashes.filter((c) => c.outcome === 'defaite').length,
  draws: clashes.filter((c) => c.outcome === 'nul').length,
})

const rights = (guild: GuildAccess) => ({
  canManage: guild.perms.includes('clan.gerer'),
  canSetStatus: guild.perms.includes('clan.statut'),
})

export const registerClansRoutes = ({ route, requireGuild, fail }: ClansDeps) => {
  const G = '/api/guilds/:g'
  const find = (id: string) => {
    const state = CLANS.find((item) => item.clan.id === decodeURIComponent(id))
    if (!state) throw fail(404, 'Ce clan n’est pas (ou plus) dans la liste de ce serveur.')
    return state
  }
  const writer = (m: string[], perm: Perm) => {
    const guild = requireGuild(m[1] ?? '', perm)
    if (!guild.inGroup) throw fail(422, 'Tu n’as pas le rôle membre : rien n’est enregistré à ton nom.')
    return guild
  }
  const naming = (body: { name: string; tag?: string | null }, except: string | null) => {
    const checked = checkClan({ name: body.name, tag: body.tag ?? '' })
    if (!checked.ok) throw fail(422, checked.error)
    const others = CLANS.filter((s) => s.clan.id !== except)
    if (others.some((s) => s.clan.name.toLowerCase() === checked.value.name.toLowerCase())) {
      throw fail(409, 'Un clan de ce nom est déjà dans la liste.')
    }
    const tag = checked.value.tag?.toLowerCase()
    if (tag && others.some((s) => s.clan.tag?.toLowerCase() === tag)) {
      throw fail(409, 'Un clan porte déjà ce tag dans la liste.')
    }
    return checked.value
  }

  route('GET', `${G}/clans`, (m): ClanBoard => {
    const guild = requireGuild(m[1] ?? '', 'clan.voir')
    return {
      clans: CLANS.toSorted((a, b) => a.clan.name.localeCompare(b.clan.name)).map(({ clan, notes, clashes }) => ({
        id: clan.id,
        name: clan.name,
        tag: clan.tag,
        status: clan.status,
        statusChangedAt: clan.statusChangedAt,
        tally: tally(clashes),
        lastClashAt: clashes[0]?.at ?? null,
        notes: notes.length,
      })),
      ...rights(guild),
    }
  })
  route('POST', `${G}/clans`, (m, _p, body): ClanView => {
    const guild = writer(m, 'clan.gerer')
    const input = body as ClanInput
    const status = input.status ?? 'neutre'
    if (status !== 'neutre' && !rights(guild).canSetStatus) {
      throw fail(403, 'Seuls les Leads fixent le statut d’un clan : il est ajouté neutre, un Lead le change ensuite.')
    }
    const { name, tag } = naming(input, null)
    const clan = { ...clanOf(name, tag, status, 0), createdBy: ME, updatedBy: ME }
    CLANS.push({ clan, notes: [], clashes: [] })
    return clan
  })
  route('GET', `${G}/clans/:clan`, (m): ClanDetailView => {
    const guild = requireGuild(m[1] ?? '', 'clan.voir')
    const { clan, notes, clashes } = find(m[2] ?? '')
    return { clan, notes, clashes, tally: tally(clashes), ...rights(guild) }
  })
  route('PUT', `${G}/clans/:clan`, (m, _p, body): ClanView => {
    writer(m, 'clan.gerer')
    const state = find(m[2] ?? '')
    const { name, tag } = naming(body as ClanEdit, state.clan.id)
    state.clan = { ...state.clan, name, tag, updatedBy: ME, updatedAt: iso(Date.now()) }
    return state.clan
  })
  route('PUT', `${G}/clans/:clan/statut`, (m, _p, body): ClanView => {
    writer(m, 'clan.statut')
    const state = find(m[2] ?? '')
    const { status } = body as ClanStatusInput
    if (status !== state.clan.status) state.clan = { ...state.clan, status, statusChangedAt: iso(Date.now()) }
    return state.clan
  })
  route('DELETE', `${G}/clans/:clan`, (m) => {
    writer(m, 'clan.statut')
    const state = find(m[2] ?? '')
    CLANS.splice(CLANS.indexOf(state), 1)
    return null
  })
  route('POST', `${G}/clans/:clan/notes`, (m, _p, body): ClanNoteView => {
    writer(m, 'clan.gerer')
    const state = find(m[2] ?? '')
    const text = String((body as { body?: string }).body ?? '').trim()
    if (text === '' || [...text].length > NOTE_MAX) throw fail(422, `La note tient en 1 à ${NOTE_MAX} caractères.`)
    const note = { id: nextId(), body: text, author: ME, createdAt: iso(Date.now()) }
    state.notes.unshift(note)
    return note
  })
  route('DELETE', `${G}/clans/:clan/notes/:note`, (m) => {
    writer(m, 'clan.gerer')
    const state = find(m[2] ?? '')
    state.notes = state.notes.filter((note) => note.id !== decodeURIComponent(m[3] ?? ''))
    return null
  })
  route('POST', `${G}/clans/:clan/affrontements`, (m, _p, body): ClanClashView => {
    writer(m, 'clan.gerer')
    const state = find(m[2] ?? '')
    const input = body as ClanClashInput
    const checked = checkClash({ date: input.date ?? '', time: input.time ?? '', note: input.note ?? '' }, Date.now())
    if (!checked.ok) throw fail(422, checked.error)
    const at = checked.value.date ? Date.parse(`${checked.value.date}T${checked.value.time ?? '12:00'}:00`) : Date.now()
    const saved = {
      ...clash('manuel', [0, input.outcome], 'Affrontement noté par le staff', checked.value.note),
      at: iso(at),
    }
    state.clashes = [saved, ...state.clashes].toSorted((a, b) => b.at.localeCompare(a.at))
    return saved
  })
  route('DELETE', `${G}/clans/:clan/affrontements/:clash`, (m) => {
    writer(m, 'clan.gerer')
    const state = find(m[2] ?? '')
    state.clashes = state.clashes.filter((c) => c.source !== 'manuel' || c.sourceId !== decodeURIComponent(m[3] ?? ''))
    return null
  })
}
