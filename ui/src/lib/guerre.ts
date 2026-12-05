// Écran de guerre : op suivie, phase et compte à rebours à l'heure du client, présents par trio, places
// manquantes, qui vient sans être en jeu. Les données viennent des requêtes des ops, du raid et de l'accueil.

import type { Composition, MemberRef, OpPhase, OpView, PhaseView } from '@/api/types'

import { phaseLabel } from './ops'

/** Une op simple compte comme « en cours » dès l'ouverture de son vocal, 30 minutes avant le début. */
export const LEAD_MS = 30 * 60_000

/** Début de la fenêtre d'une op : ouverture des enchères d'un conflit, ou 30 minutes avant le début. */
const windowStart = (op: OpView): number =>
  op.phases.length > 0 ? Date.parse(op.phases[0]?.startsAt ?? op.startsAt) : Date.parse(op.startsAt) - LEAD_MS

export type PickedOp = {
  op: OpView | null
  /** L'op demandée dans l'adresse est close ou inconnue : on suit la suivante. */
  wantedGone: boolean
}

/**
 * Op affichée parmi les ops ouvertes : celle de l'adresse si elle l'est encore, sinon l'op en cours (la plus
 * ancienne d'abord), sinon la prochaine, sinon la dernière dépassée qui n'a pas été close.
 */
export const pickOp = (upcoming: readonly OpView[], now: number, wanted?: string): PickedOp => {
  const asked = wanted === undefined ? undefined : upcoming.find((op) => op.id === wanted)
  if (asked) return { op: asked, wantedGone: false }
  const byStart = upcoming.toSorted((a, b) => Date.parse(a.startsAt) - Date.parse(b.startsAt))
  const running = byStart.find((op) => windowStart(op) <= now && now < Date.parse(op.endsAt))
  const next = byStart.find((op) => windowStart(op) > now)
  const overdue = byStart.findLast((op) => Date.parse(op.endsAt) <= now)
  return { op: running ?? next ?? overdue ?? null, wantedGone: wanted !== undefined }
}

/** Phase d'un conflit à `now` (début compris, fin exclue). */
export const phaseAt = (phases: readonly PhaseView[], now: number): OpPhase | null =>
  phases.find((phase) => Date.parse(phase.startsAt) <= now && now < Date.parse(phase.endsAt))?.phase ?? null

export type CountdownTarget = { label: string; at: number | null }

/** Prochaine échéance de l'op : ouverture ou fin de phase pour un conflit, début puis fin prévue sinon. */
export const countdownTarget = (op: OpView, now: number): CountdownTarget => {
  if (op.phases.length === 0) {
    const starts = Date.parse(op.startsAt)
    const ends = Date.parse(op.endsAt)
    if (now < starts) return { label: 'Début dans', at: starts }
    if (now < ends) return { label: 'Fin prévue dans', at: ends }
    return { label: 'Fin prévue dépassée', at: null }
  }
  const index = op.phases.findIndex((phase) => now < Date.parse(phase.endsAt))
  const phase = op.phases[index]
  if (!phase) return { label: 'Combat terminé', at: null }
  const label = phaseLabel(op.kind, phase.phase)
  if (now < Date.parse(phase.startsAt)) return { label: `${label} dans`, at: Date.parse(phase.startsAt) }
  // Pendant la pause, on attend le combat ; sinon la fin de la phase en cours.
  if (phase.phase === 'pause') return { label: 'Combat dans', at: Date.parse(phase.endsAt) }
  const end = phase.phase === 'combat' ? 'Fin du combat' : `Fin des ${label.toLowerCase()}`
  return { label: `${end} dans`, at: Date.parse(phase.endsAt) }
}

const two = (n: number) => String(n).padStart(2, '0')

/** Temps restant en chiffres : « 05:09 », « 1:02:05 » ; la seconde entamée compte. */
export const clock = (ms: number): string => {
  const total = Math.max(0, Math.ceil(ms / 1000))
  const hours = Math.floor(total / 3600)
  const rest = `${two(Math.floor((total % 3600) / 60))}:${two(total % 60)}`
  return hours > 0 ? `${hours}:${rest}` : rest
}

export type TrioRow = {
  teamId: string
  name: string
  /** Titulaires qui viennent puis remplaçants qui prennent une place. */
  coming: { member: MemberRef; late: boolean }[]
  missing: number
  suggested: MemberRef[]
  absent: boolean
}

/** Présents de chaque trio de la composition (vide pour une op hors cycle). */
export const trioRows = (composition: Composition | null): TrioRow[] =>
  (composition?.teams ?? []).map((team) => ({
    teamId: team.teamId,
    name: team.name,
    coming: [
      ...team.titulaires
        .filter((t) => t.status === 'present' || t.status === 'retard')
        .map((t) => ({ member: t.member, late: t.status === 'retard' })),
      ...team.fill.map((member) => ({ member, late: false })),
    ],
    missing: team.missing,
    suggested: team.suggested,
    absent: team.absent,
  }))

/** Places encore libres sur l'effectif visé (présents et retards comptés) ; `null` : effectif libre. */
export const missingPlaces = (op: OpView): number | null =>
  op.size === null ? null : Math.max(0, op.size - op.counts.present - op.counts.retard)

/** Membres qui ont répondu Présent ou Retard mais ne sont pas en jeu. */
export const notInGame = (op: OpView, inGame: ReadonlySet<string>): MemberRef[] =>
  op.responses.filter((r) => r.status !== 'absent' && !inGame.has(r.member.id)).map((r) => r.member)
