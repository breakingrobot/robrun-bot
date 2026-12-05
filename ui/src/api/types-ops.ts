/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : ops du clan, réponses, absences, assiduité.
 *
 * GET    /api/guilds/:g/ops                       → OpsBoard (`op.repondre`)
 * POST   /api/guilds/:g/ops  OpCreate             → OpView (`op.creer`)
 * PUT    /api/guilds/:g/ops/:op/reponse  OpAnswer → OpView (`op.repondre`, membre du clan)
 * POST   /api/guilds/:g/ops/:op/cloture  OpClose  → OpView (`op.creer`)
 * GET    /api/guilds/:g/ops.ics                   → calendrier iCalendar (`op.repondre`)
 * GET    /api/guilds/:g/absences                  → AbsencesResponse (`op.repondre`)
 * POST   /api/guilds/:g/absences  AbsenceCreate   → AbsenceCreated (`op.repondre`, membre du clan)
 * DELETE /api/guilds/:g/absences/:absence         → 204
 * GET    /api/guilds/:g/ops/assiduite?jours       → Attendance (`op.assiduite`)
 */

import type { MemberRef } from './types'

export type OpKind = 'commerce' | 'district' | 'braquage' | 'raid' | 'defense'
export type OpStatus = 'present' | 'retard' | 'absent'
export type OpOutcome = 'reussie' | 'echouee' | 'annulee'
/** Phase d'un conflit : enchères (ou revendications), pause, combat. */
export type OpPhase = 'encheres' | 'pause' | 'combat'

export type PhaseView = { phase: OpPhase; startsAt: string; endsAt: string }

export type OpResponse = {
  member: MemberRef
  status: OpStatus
  /** Posée d'office par une absence déclarée. */
  fromAbsence: boolean
  respondedAt: string
}

export type TeamLine = {
  teamId: string
  name: string
  titulaires: { member: MemberRef; status: OpStatus | null }[]
  /** Remplaçants de l'équipe qui viennent et prennent une place du trio. */
  fill: MemberRef[]
  /** Places encore libres dans le trio. */
  missing: number
  /** Proposés pour ces places : réserve, puis membres sans équipe qui viennent. */
  suggested: MemberRef[]
  /** Personne de l'équipe ne vient. */
  absent: boolean
}

export type Composition = {
  teams: TeamLine[]
  /** `null` : effectif libre. */
  neededTrios: number | null
  completeTrios: number
  free: MemberRef[]
}

export type OpView = {
  id: string
  kind: OpKind
  title: string
  /** Titre complet, comme sur Discord. */
  label: string
  size: number | null
  /** Début ; pour un conflit, début du combat. */
  startsAt: string
  endsAt: string
  phases: PhaseView[]
  currentPhase: OpPhase | null
  /** Serveur de jeu du cycle de l'op, s'il est encore en cours. */
  server: string | null
  createdBy: MemberRef
  messageUrl: string | null
  voiceChannelId: string | null
  closedAt: string | null
  outcome: OpOutcome | null
  resultNote: string | null
  responses: OpResponse[]
  counts: Record<OpStatus, number>
  mine: OpStatus | null
  composition: Composition | null
}

export type OpKindInfo = {
  kind: OpKind
  label: string
  emoji: string
  /** L'heure saisie est celle du combat. */
  conflict: boolean
  defaultSize: number | null
  /** `null` : de 1 à `maxSize`. */
  sizes: number[] | null
  /** Prochain combat (conflits), proposé dans le formulaire. */
  nextCombat: string | null
}

export type OpsBoard = {
  upcoming: OpView[]
  past: OpView[]
  canCreate: boolean
  canSeeAttendance: boolean
  kinds: OpKindInfo[]
  maxSize: number
  /** Serveurs de jeu en cours : choix obligatoire s'il y en a plusieurs. */
  cycles: { id: string; label: string }[]
}

export type OpCreate = {
  kind: OpKind
  title?: string | null
  /** `YYYY-MM-DD`, jour de Paris. */
  date?: string | null
  /** `HH:MM`, heure de Paris. */
  time: string
  size?: number | null
  cycleId?: string | null
}

export type OpClose = { outcome: OpOutcome; note?: string | null }

export type Absence = {
  id: string
  member: MemberRef
  /** `YYYY-MM-DD`, compris. */
  startsOn: string
  endsOn: string
  reason: string | null
}

export type AbsencesResponse = { items: Absence[] }

export type AbsenceCreate = { startsOn: string; endsOn?: string | null; reason?: string | null }

export type AbsenceCreated = { absence: Absence; applied: number }

export type AttendanceRow = {
  member: MemberRef
  present: number
  retard: number
  absent: number
  unanswered: number
  /** Part des ops où il est venu (présent ou en retard), en % ; `null` sans op. */
  rate: number | null
}

export type Attendance = {
  from: string
  to: string
  days: number
  /** Ops closes de la période, annulées exclues. */
  ops: number
  rows: AttendanceRow[]
  absences: Absence[]
}
