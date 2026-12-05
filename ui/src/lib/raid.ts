// Alerte raid : libellés des issues, étape d'une alerte (prévenus, appel au rôle), contrôle de l'emplacement
// d'une base avant envoi (mêmes bornes que le bot).

import type { RaidAlertView, RaidBaseInput, RaidOutcome } from '@/api/types'

/** Délai avant l'appel à tout le rôle Défense quand personne n'arrive. */
export const ESCALATION_MS = 60_000

export const DISTRICTS = 10
export const COLONIES = 51
export const PLOT_MAX = 20
export const ATTACKER_MAX = 60

export const OUTCOME_LABELS: Record<RaidOutcome, string> = {
  repousse: 'Repoussé',
  raidee: 'Base raidée',
  fausse_alerte: 'Fausse alerte',
}

export const OUTCOME_ORDER: readonly RaidOutcome[] = ['repousse', 'raidee', 'fausse_alerte']

export type AlertStage =
  /** Défenseurs en jeu prévenus ; appel au rôle dans `callIn` secondes. */
  | { kind: 'warned'; warned: number; callIn: number }
  /** Au moins un « J'arrive » : pas d'appel au rôle. */
  | { kind: 'answered' }
  /** Tout le rôle Défense a été appelé. */
  | { kind: 'called' }
  | { kind: 'closed' }

export const alertStage = (alert: RaidAlertView, now: number): AlertStage => {
  if (alert.closedAt !== null) return { kind: 'closed' }
  if (alert.escalatedAt !== null) return { kind: 'called' }
  if (alert.responders.length > 0) return { kind: 'answered' }
  const left = Date.parse(alert.raisedAt) + ESCALATION_MS - now
  return { kind: 'warned', warned: alert.warnedCount, callIn: Math.max(0, Math.ceil(left / 1000)) }
}

export type SpotDraft = { district: string; colony: string; plot: string }

const whole = (value: string, max: number): number | null => {
  const text = value.trim()
  if (!/^\d+$/u.test(text)) return null
  const number = Number(text)
  return number >= 1 && number <= max ? number : null
}

/** Emplacement saisi → corps de la requête, ou le message à montrer. */
export const checkSpot = (draft: SpotDraft): { ok: true; value: RaidBaseInput } | { ok: false; error: string } => {
  const district = whole(draft.district, DISTRICTS)
  if (district === null) return { ok: false, error: `Le district va de 1 à ${DISTRICTS}.` }
  const colony = whole(draft.colony, COLONIES)
  if (colony === null) return { ok: false, error: `La colonie va de 1 à ${COLONIES}.` }
  const plot = draft.plot.trim()
  if (plot === '') return { ok: false, error: 'Indiquez le numéro de terrain.' }
  if ([...plot].length > PLOT_MAX) return { ok: false, error: `Le terrain tient en ${PLOT_MAX} caractères.` }
  return { ok: true, value: { district, colony, plot } }
}
