// Maquette des sanctions : quelques avertissements et notes, une levée. État en mémoire ; règles du bot reprises à
// l'essentiel (motif borné, pas soi-même, levée unique, jamais d'une sanction qui vous vise).

import type {
  GuildAccess,
  MemberRef,
  Perm,
  SanctionBoard,
  SanctionCreate,
  SanctionLift,
  SanctionMemberView,
  SanctionView,
} from '@/api/types'
import { checkReason, LIFT_REASON_MAX, REASON_MAX } from '@/lib/sanctions'

import { ME, member, MEMBERS, nextId, NOW } from './fixtures'

type Route = (
  method: string,
  pattern: string,
  handler: (m: string[], p: URLSearchParams, body: unknown) => unknown,
) => void

export type SanctionDeps = {
  route: Route
  requireGuild: (guildId: string, perm?: Perm | 'admin') => GuildAccess
  fail: (status: number, message: string) => Error
}

const DAY = 86_400_000
const iso = (at: number) => new Date(at).toISOString()

type Stored = Omit<SanctionView, 'canLift'>

type Draft = { who: MemberRef; kind: SanctionView['kind']; reason: string; daysAgo: number; by: MemberRef }

const sanction = ({ who, kind, reason, daysAgo, by }: Draft): Stored => ({
  id: nextId(),
  member: who,
  kind,
  reason,
  author: by,
  createdAt: iso(NOW - daysAgo * DAY),
  notified: kind === 'avertissement' ? true : null,
  liftedAt: null,
  liftedBy: null,
  liftReason: null,
})

const SANCTIONS: Stored[] = [
  sanction({
    who: member(4),
    kind: 'avertissement',
    reason: 'Insultes répétées en vocal pendant l’op de samedi.',
    daysAgo: 1,
    by: member(2),
  }),
  sanction({
    who: member(4),
    kind: 'note',
    reason: 'Absent sans prévenir à deux ops de suite.',
    daysAgo: 6,
    by: member(2),
  }),
  {
    ...sanction({
      who: member(7),
      kind: 'avertissement',
      reason: 'Spam de mentions dans le salon général.',
      daysAgo: 12,
      by: ME,
    }),
    notified: false,
  },
  {
    ...sanction({
      who: member(9),
      kind: 'avertissement',
      reason: 'Ressources prises dans le coffre d’une autre équipe.',
      daysAgo: 20,
      by: member(2),
    }),
    liftedAt: iso(NOW - 15 * DAY),
    liftedBy: ME,
    liftReason: 'Malentendu : l’équipe avait donné son accord.',
  },
]

const view = (stored: Stored, manage: boolean): SanctionView => ({
  ...stored,
  canLift: manage && stored.liftedAt === null && stored.member.id !== ME.id,
})

const tallies = (): SanctionMemberView[] => {
  const byMember = new Map<string, SanctionMemberView>()
  for (const s of SANCTIONS) {
    const row = byMember.get(s.member.id) ?? {
      member: s.member,
      activeWarnings: 0,
      notes: 0,
      lifted: 0,
      lastAt: s.createdAt,
    }
    if (s.liftedAt !== null) row.lifted += 1
    else if (s.kind === 'avertissement') row.activeWarnings += 1
    else row.notes += 1
    if (s.createdAt > row.lastAt) row.lastAt = s.createdAt
    byMember.set(s.member.id, row)
  }
  return [...byMember.values()].toSorted((a, b) => b.lastAt.localeCompare(a.lastAt))
}

const newest = (a: Stored, b: Stored) => b.createdAt.localeCompare(a.createdAt)

export const registerSanctionRoutes = ({ route, requireGuild, fail }: SanctionDeps) => {
  const G = '/api/guilds/:g'
  route('GET', `${G}/sanctions`, (m, p): SanctionBoard => {
    const guild = requireGuild(m[1] ?? '', 'sanction.voir')
    const manage = guild.perms.includes('sanction.gerer')
    const membre = p.get('membre')
    return {
      canManage: manage,
      members: tallies().filter((t) => !membre || t.member.id === membre),
      sanctions: SANCTIONS.filter((s) => !membre || s.member.id === membre)
        .toSorted(newest)
        .map((s) => view(s, manage)),
      candidates: manage
        ? MEMBERS.filter((who) => who.id !== ME.id).toSorted((a, b) => a.name.localeCompare(b.name))
        : [],
    }
  })
  route('POST', `${G}/sanctions`, (m, _p, body): SanctionView => {
    requireGuild(m[1] ?? '', 'sanction.gerer')
    const input = body as SanctionCreate
    const error = checkReason(input.reason, REASON_MAX)
    if (error) throw fail(422, error)
    if (input.userId === ME.id) throw fail(422, 'Tu ne peux pas te sanctionner toi-même.')
    const who = MEMBERS.find((candidate) => candidate.id === input.userId)
    if (!who) throw fail(422, 'Membre inconnu.')
    const stored: Stored = {
      ...sanction({ who, kind: input.kind, reason: input.reason.trim(), daysAgo: 0, by: ME }),
      createdAt: iso(Date.now()),
      notified: input.kind === 'avertissement' && input.notify ? true : null,
    }
    SANCTIONS.push(stored)
    return view(stored, true)
  })
  route('POST', `${G}/sanctions/:sanction/levee`, (m, _p, body): SanctionView => {
    requireGuild(m[1] ?? '', 'sanction.gerer')
    const stored = SANCTIONS.find((s) => s.id === decodeURIComponent(m[2] ?? ''))
    if (!stored) throw fail(404, 'Sanction introuvable sur ce serveur.')
    if (stored.liftedAt !== null) throw fail(409, 'Cette sanction est déjà levée.')
    if (stored.member.id === ME.id) throw fail(403, 'Tu ne peux pas lever une sanction qui te vise.')
    const reason = (body as SanctionLift).reason?.trim() || null
    if (reason && checkReason(reason, LIFT_REASON_MAX)) throw fail(422, checkReason(reason, LIFT_REASON_MAX) ?? '')
    Object.assign(stored, { liftedAt: iso(Date.now()), liftedBy: ME, liftReason: reason })
    return view(stored, true)
  })
}
