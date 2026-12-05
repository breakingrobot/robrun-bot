// Maquette des ops : ops à venir et passées, réponses, absences, assiduité. État en mémoire ; règles du bot
// reprises à l'essentiel (une absence compte absent d'office, une op close ne prend plus de réponse).

import type {
  Absence,
  AbsenceCreate,
  Attendance,
  Composition,
  GuildAccess,
  MemberRef,
  OpClose,
  OpCreate,
  OpKind,
  OpKindInfo,
  OpStatus,
  OpView,
  OpsBoard,
  Perm,
} from '@/api/types'

import { addDays, ME, member, nextId, NOW, parisDay } from './fixtures'

type Route = (
  method: string,
  pattern: string,
  handler: (m: string[], p: URLSearchParams, body: unknown) => unknown,
) => void

export type OpsDeps = {
  route: Route
  requireGuild: (guildId: string, perm?: Perm | 'admin') => GuildAccess
  fail: (status: number, message: string) => Error
}

const HOUR = 3_600_000
const iso = (at: number) => new Date(at).toISOString()

const KINDS: OpKindInfo[] = [
  {
    kind: 'commerce',
    label: 'Conflit de commerce',
    emoji: '🏪',
    conflict: true,
    defaultSize: 3,
    sizes: [3, 6, 12],
    nextCombat: iso(NOW + 3 * HOUR),
  },
  {
    kind: 'district',
    label: 'Conflit de district',
    emoji: '🗺️',
    conflict: true,
    defaultSize: 12,
    sizes: [12],
    nextCombat: iso(NOW + 9 * HOUR),
  },
  {
    kind: 'braquage',
    label: 'Braquage',
    emoji: '💰',
    conflict: false,
    defaultSize: null,
    sizes: null,
    nextCombat: null,
  },
  { kind: 'raid', label: 'Raid', emoji: '💣', conflict: false, defaultSize: null, sizes: null, nextCombat: null },
  { kind: 'defense', label: 'Défense', emoji: '🛡️', conflict: false, defaultSize: null, sizes: null, nextCombat: null },
]

type OpState = {
  id: string
  kind: OpKind
  title: string
  size: number | null
  startsAt: number
  closedAt: number | null
  outcome: OpView['outcome']
  resultNote: string | null
  responses: { member: MemberRef; status: OpStatus; fromAbsence: boolean; respondedAt: string }[]
}

const answer = (index: number, status: OpStatus) => ({
  member: member(index),
  status,
  fromAbsence: false,
  respondedAt: iso(NOW - index * HOUR),
})

const OPS: OpState[] = [
  {
    id: 'op-commerce',
    kind: 'commerce',
    title: 'Port de Saint-Nazaire',
    size: 6,
    startsAt: NOW + 3 * HOUR,
    closedAt: null,
    outcome: null,
    resultNote: null,
    responses: [answer(1, 'present'), answer(2, 'present'), answer(3, 'retard'), answer(4, 'absent')],
  },
  {
    id: 'op-raid',
    kind: 'raid',
    title: 'Base des Corbeaux',
    size: null,
    startsAt: NOW + 30 * HOUR,
    closedAt: null,
    outcome: null,
    resultNote: null,
    responses: [answer(5, 'present')],
  },
  {
    id: 'op-defense',
    kind: 'defense',
    title: 'Défense',
    size: null,
    startsAt: NOW - 50 * HOUR,
    closedAt: NOW - 48 * HOUR,
    outcome: 'reussie',
    resultNote: 'Trois assaillants repoussés.',
    responses: [answer(0, 'present'), answer(1, 'present'), answer(2, 'absent'), answer(6, 'retard')],
  },
]

const ABSENCES: Absence[] = [
  { id: 'abs-1', member: member(7), startsOn: parisDay(NOW), endsOn: addDays(parisDay(NOW), 4), reason: 'Déplacement' },
]

const label = (op: OpState) => {
  const info = KINDS.find((kind) => kind.kind === op.kind)
  const head = `${info?.emoji ?? ''} ${info?.label ?? op.kind}`
  return op.title && op.title !== info?.label ? `${head} · ${op.title}` : head
}

const phases = (op: OpState): OpView['phases'] => {
  if (op.kind !== 'commerce' && op.kind !== 'district') return []
  const combat = op.startsAt
  const auction =
    op.kind === 'commerce' ? [combat - 3.5 * HOUR, combat - HOUR] : [combat - 11 * HOUR, combat - 2 * HOUR]
  return [
    { phase: 'encheres', startsAt: iso(auction[0] ?? combat), endsAt: iso(auction[1] ?? combat) },
    { phase: 'pause', startsAt: iso(auction[1] ?? combat), endsAt: iso(combat) },
    { phase: 'combat', startsAt: iso(combat), endsAt: iso(combat + HOUR / 2) },
  ]
}

const composition = (op: OpState): Composition | null => {
  if (op.kind !== 'commerce') return null
  const status = (index: number) => op.responses.find((r) => r.member.id === member(index).id)?.status ?? null
  return {
    neededTrios: op.size === null ? null : op.size / 3,
    completeTrios: 1,
    free: [],
    teams: [
      {
        teamId: 't1',
        name: 'Les Faucons',
        titulaires: [1, 2, 3].map((index) => ({ member: member(index), status: status(index) })),
        fill: [],
        missing: 0,
        suggested: [],
        absent: false,
      },
      {
        teamId: 't2',
        name: 'Équipe Rouge',
        titulaires: [4, 8, 9].map((index) => ({ member: member(index), status: status(index) })),
        fill: [],
        missing: 3,
        suggested: [member(10)],
        absent: true,
      },
    ],
  }
}

const view = (op: OpState): OpView => {
  const count = (status: OpStatus) => op.responses.filter((r) => r.status === status).length
  const all = phases(op)
  const current =
    op.closedAt === null ? all.find((p) => Date.parse(p.startsAt) <= NOW && NOW < Date.parse(p.endsAt)) : undefined
  return {
    id: op.id,
    kind: op.kind,
    title: op.title,
    label: label(op),
    size: op.size,
    startsAt: iso(op.startsAt),
    endsAt: all.at(-1)?.endsAt ?? iso(op.startsAt + HOUR),
    phases: all,
    currentPhase: current?.phase ?? null,
    server: op.closedAt === null ? 'EU-0 1810 · Burning Peak' : null,
    createdBy: member(1),
    messageUrl: null,
    voiceChannelId: null,
    closedAt: op.closedAt === null ? null : iso(op.closedAt),
    outcome: op.outcome,
    resultNote: op.resultNote,
    responses: op.responses,
    counts: { present: count('present'), retard: count('retard'), absent: count('absent') },
    mine: op.responses.find((r) => r.member.id === ME.id)?.status ?? null,
    composition: op.closedAt === null ? composition(op) : null,
  }
}

const textOf = (value: string | null | undefined) => value?.trim() || null

export const registerOpsRoutes = ({ route, requireGuild, fail }: OpsDeps) => {
  const G = '/api/guilds/:g'
  const findOp = (id: string) => {
    const op = OPS.find((item) => item.id === decodeURIComponent(id))
    if (!op) throw fail(404, "Cette op n'existe pas (ou plus) sur ce serveur.")
    return op
  }

  route('GET', `${G}/ops`, (m): OpsBoard => {
    const guild = requireGuild(m[1] ?? '', 'op.repondre')
    return {
      upcoming: OPS.filter((op) => op.closedAt === null)
        .toSorted((a, b) => a.startsAt - b.startsAt)
        .map((op) => view(op)),
      past: OPS.filter((op) => op.closedAt !== null)
        .toSorted((a, b) => b.startsAt - a.startsAt)
        .map((op) => view(op)),
      canCreate: guild.perms.includes('op.creer'),
      canSeeAttendance: guild.perms.includes('op.assiduite'),
      kinds: KINDS,
      maxSize: 30,
      cycles: [{ id: 'c1', label: 'EU-0 1810 · Burning Peak' }],
    }
  })
  route('POST', `${G}/ops`, (m, _p, body): OpView => {
    requireGuild(m[1] ?? '', 'op.creer')
    const input = body as OpCreate
    const [hour = 21, minute = 0] = input.time.split(':').map(Number)
    const day = input.date ?? parisDay(NOW)
    // Heure de Paris approchée (UTC+1) : la maquette n'a pas besoin de mieux.
    const startsAt = Date.parse(`${day}T${String(hour).padStart(2, '0')}:${String(minute).padStart(2, '0')}:00+01:00`)
    if (Number.isNaN(startsAt)) throw fail(422, 'Date ou heure illisible.')
    const info = KINDS.find((kind) => kind.kind === input.kind)
    const op: OpState = {
      id: nextId(),
      kind: input.kind,
      title: textOf(input.title) ?? info?.label ?? input.kind,
      size: input.size ?? info?.defaultSize ?? null,
      startsAt,
      closedAt: null,
      outcome: null,
      resultNote: null,
      responses: [],
    }
    OPS.push(op)
    return view(op)
  })
  route('PUT', `${G}/ops/:op/reponse`, (m, _p, body): OpView => {
    requireGuild(m[1] ?? '', 'op.repondre')
    const op = findOp(m[2] ?? '')
    if (op.closedAt !== null) throw fail(409, 'Cette op est close : les réponses sont fermées.')
    const { status } = body as { status: OpStatus }
    op.responses = [
      ...op.responses.filter((r) => r.member.id !== ME.id),
      { member: ME, status, fromAbsence: false, respondedAt: iso(Date.now()) },
    ]
    return view(op)
  })
  route('POST', `${G}/ops/:op/cloture`, (m, _p, body): OpView => {
    requireGuild(m[1] ?? '', 'op.creer')
    const op = findOp(m[2] ?? '')
    if (op.closedAt !== null) throw fail(409, 'Cette op est déjà close.')
    const input = body as OpClose
    op.closedAt = Date.now()
    op.outcome = input.outcome
    op.resultNote = textOf(input.note)
    return view(op)
  })
  route('GET', `${G}/ops/assiduite`, (m, p): Attendance => {
    requireGuild(m[1] ?? '', 'op.assiduite')
    const days = Number(p.get('jours') ?? 30)
    const closed = OPS.filter((op) => op.closedAt !== null && op.outcome !== 'annulee')
    const rows = Array.from({ length: 12 }, (_, index) => {
      const mine = closed.map((op) => op.responses.find((r) => r.member.id === member(index).id)?.status)
      const n = (status: OpStatus) => mine.filter((s) => s === status).length
      const present = n('present')
      const retard = n('retard')
      const absent = n('absent')
      const rate = closed.length > 0 ? Math.round(((present + retard) * 100) / closed.length) : null
      return {
        member: member(index),
        present,
        retard,
        absent,
        unanswered: closed.length - present - retard - absent,
        rate,
      }
    })
    return { from: iso(NOW - days * 24 * HOUR), to: iso(NOW), days, ops: closed.length, rows, absences: ABSENCES }
  })
  route('GET', `${G}/absences`, (m) => {
    requireGuild(m[1] ?? '', 'op.repondre')
    return { items: ABSENCES.filter((absence) => absence.member.id === ME.id) }
  })
  route('POST', `${G}/absences`, (m, _p, body) => {
    requireGuild(m[1] ?? '', 'op.repondre')
    const input = body as AbsenceCreate
    const endsOn = input.endsOn ?? input.startsOn
    if (endsOn < input.startsOn) throw fail(422, "La fin de l'absence est avant son début.")
    const absence: Absence = {
      id: nextId(),
      member: ME,
      startsOn: input.startsOn,
      endsOn,
      reason: textOf(input.reason),
    }
    ABSENCES.push(absence)
    let applied = 0
    for (const op of OPS) {
      const day = parisDay(op.startsAt)
      if (op.closedAt !== null || day < absence.startsOn || day > endsOn) continue
      if (op.responses.some((r) => r.member.id === ME.id)) continue
      op.responses.push({ member: ME, status: 'absent', fromAbsence: true, respondedAt: iso(Date.now()) })
      applied += 1
    }
    return { absence, applied }
  })
  route('DELETE', `${G}/absences/:absence`, (m) => {
    requireGuild(m[1] ?? '', 'op.repondre')
    const index = ABSENCES.findIndex(
      (absence) => absence.id === decodeURIComponent(m[2] ?? '') && absence.member.id === ME.id,
    )
    if (index === -1) throw fail(404, "Cette absence n'existe pas, ou n'est pas à toi.")
    ABSENCES.splice(index, 1)
    for (const op of OPS) {
      if (op.closedAt === null) op.responses = op.responses.filter((r) => !(r.member.id === ME.id && r.fromAbsence))
    }
  })
}
