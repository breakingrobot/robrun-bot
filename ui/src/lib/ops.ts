// Ops : libellés, phases, pré-remplissage du formulaire (heure de Paris), périodes d'absence.

import type { Absence, OpKind, OpKindInfo, OpOutcome, OpPhase, OpStatus } from '@/api/types'

import { formatDay } from './format'

export const STATUS_LABELS: Record<OpStatus, string> = { present: 'Présent', retard: 'Retard', absent: 'Absent' }

export const STATUS_ORDER: readonly OpStatus[] = ['present', 'retard', 'absent']

export const OUTCOME_LABELS: Record<OpOutcome, string> = {
  reussie: 'Réussie',
  echouee: 'Échouée',
  annulee: 'Annulée',
}

/** Phase d'un conflit : les enchères du district sont des revendications. */
export const phaseLabel = (kind: OpKind, phase: OpPhase): string => {
  if (phase === 'encheres') return kind === 'district' ? 'Revendications' : 'Enchères'
  return phase === 'pause' ? 'Pause' : 'Combat'
}

/** Effectif lisible : « 3v3 » pour un conflit, « 8 joueurs » sinon, « libre » sans effectif. */
export const sizeLabel = (conflict: boolean, size: number | null): string => {
  if (size === null) return 'Effectif libre'
  return conflict ? `${size}v${size}` : `${size} joueur${size > 1 ? 's' : ''}`
}

const parisFormat = new Intl.DateTimeFormat('en-CA', {
  timeZone: 'Europe/Paris',
  year: 'numeric',
  month: '2-digit',
  day: '2-digit',
  hour: '2-digit',
  minute: '2-digit',
  hourCycle: 'h23',
})

/** Instant ISO → jour `YYYY-MM-DD` et heure `HH:MM` de Paris (champs du formulaire). */
export const parisParts = (iso: string): { date: string; time: string } => {
  const part = (type: Intl.DateTimeFormatPartTypes) =>
    parisFormat.formatToParts(new Date(iso)).find((item) => item.type === type)?.value ?? ''
  return { date: `${part('year')}-${part('month')}-${part('day')}`, time: `${part('hour')}:${part('minute')}` }
}

/** Valeurs de départ du formulaire pour un type : prochain combat d'un conflit, effectif par défaut. */
export const formDefaults = (info: OpKindInfo, today: string): { date: string; time: string; size: string } => {
  const combat = info.nextCombat ? parisParts(info.nextCombat) : { date: today, time: '' }
  return { ...combat, size: info.defaultSize === null ? '' : String(info.defaultSize) }
}

/** « le 24 déc. 2026 » ou « du 24 déc. 2026 au 2 janv. 2027 ». */
export const absencePeriod = (absence: Pick<Absence, 'startsOn' | 'endsOn'>): string =>
  absence.startsOn === absence.endsOn
    ? `le ${formatDay(absence.startsOn)}`
    : `du ${formatDay(absence.startsOn)} au ${formatDay(absence.endsOn)}`
