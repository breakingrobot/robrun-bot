// Écran de guerre : op suivie, phase et compte à rebours à l'heure du client, présents par trio, places
// manquantes, qui vient sans être en jeu. Les données viennent des requêtes des ops, du raid et de l'accueil.

import type { MemberRef, OpPhase, OpView, PhaseView } from '@/api/types'

import { formatTime } from './format'
import { phaseLabel } from './ops'

/** Une op simple compte comme « en cours » dès l'ouverture de son vocal, 30 minutes avant le début. */
export const LEAD_MS = 30 * 60_000

/** Début de la fenêtre d'une op : ouverture des enchères d'un conflit, ou 30 minutes avant le début. */
const windowStart = (op: OpView): number =>
  op.phases.length > 0 ? Date.parse(op.phases[0]?.startsAt ?? op.startsAt) : Date.parse(op.startsAt) - LEAD_MS

/** Une op qui déborde (fin prévue passée, pas close) reste suivie jusqu'à 6 heures après sa fin prévue. */
export const OVERDUE_MS = 6 * 3_600_000

export type PickedOp = {
  op: OpView | null
  /** L'op demandée dans l'adresse est close ou inconnue : on suit la suivante. */
  wantedGone: boolean
}

/**
 * Op affichée parmi les ops ouvertes : celle de l'adresse si elle l'est encore, sinon l'op en cours (la plus
 * ancienne d'abord), sinon la dernière qui déborde depuis moins de 6 heures, sinon la prochaine, sinon la dernière
 * dépassée qui n'a pas été close.
 */
export const pickOp = (upcoming: readonly OpView[], now: number, wanted?: string): PickedOp => {
  const asked = wanted === undefined ? undefined : upcoming.find((op) => op.id === wanted)
  if (asked) return { op: asked, wantedGone: false }
  const byStart = upcoming.toSorted((a, b) => Date.parse(a.startsAt) - Date.parse(b.startsAt))
  const running = byStart.find((op) => windowStart(op) <= now && now < Date.parse(op.endsAt))
  const next = byStart.find((op) => windowStart(op) > now)
  const overdue = byStart.findLast((op) => Date.parse(op.endsAt) <= now)
  const recent = overdue && now - Date.parse(overdue.endsAt) < OVERDUE_MS ? overdue : undefined
  return { op: running ?? recent ?? next ?? overdue ?? null, wantedGone: wanted !== undefined }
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
  coming: Coming[]
  missing: number
  suggested: MemberRef[]
  absent: boolean
}

export type Coming = { member: MemberRef; late: boolean }

/** Membre qui vient, retard marqué d'après sa réponse. */
const coming = (op: OpView) => {
  const late = new Set(op.responses.filter((r) => r.status === 'retard').map((r) => r.member.id))
  return (member: MemberRef): Coming => ({ member, late: late.has(member.id) })
}

/** Présents de chaque trio de la composition (vide pour une op hors cycle). */
export const trioRows = (op: OpView): TrioRow[] => {
  const mark = coming(op)
  return (op.composition?.teams ?? []).map((team) => ({
    teamId: team.teamId,
    name: team.name,
    coming: [
      ...team.titulaires
        .filter((t) => t.status === 'present' || t.status === 'retard')
        .map((t) => ({ member: t.member, late: t.status === 'retard' })),
      ...team.fill.map((member) => mark(member)),
    ],
    missing: team.missing,
    suggested: team.suggested,
    absent: team.absent,
  }))
}

/** Viennent sans place dans un trio ni proposition (réserve, membres sans équipe). */
export const extraComing = (op: OpView): Coming[] => {
  const mark = coming(op)
  return (op.composition?.free ?? []).map((member) => mark(member))
}

/** L'instant tombe le même jour que `now` (fuseau du navigateur). */
export const sameDay = (iso: string, now: number): boolean =>
  new Date(iso).toDateString() === new Date(now).toDateString()

const weekday = new Intl.DateTimeFormat('fr-FR', { weekday: 'short', day: 'numeric', month: 'short' })

/**
 * Heure de l'op, avec le jour (« mar. 8 déc. · 21:00 ») quand ce n'est pas aujourd'hui. Fuseau du navigateur, comme
 * `formatTime` et le reste du site.
 */
export const opWhen = (iso: string, now: number): string => {
  if (sameDay(iso, now)) return formatTime(iso)
  return `${weekday.format(new Date(iso))} · ${formatTime(iso)}`
}

/** Places encore libres sur l'effectif visé (présents et retards comptés) ; `null` : effectif libre. */
export const missingPlaces = (op: OpView): number | null =>
  op.size === null ? null : Math.max(0, op.size - op.counts.present - op.counts.retard)

/** Membres qui ont répondu Présent ou Retard mais ne sont pas vus en jeu. */
export const notInGame = (op: OpView, inGame: ReadonlySet<string>): MemberRef[] =>
  op.responses.filter((r) => r.status !== 'absent' && !inGame.has(r.member.id)).map((r) => r.member)
