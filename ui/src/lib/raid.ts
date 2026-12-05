// Alerte raid : libellés des issues, étape d'une alerte (prévenus, appel au rôle), contrôle de l'emplacement
// d'une base avant envoi (mêmes règles que le bot : district nommé avec son niveau, colonie, pas de terrain).

import type { DistrictView, RaidAlertView, RaidBaseInput, RaidOutcome } from '@/api/types'
import { checkDistrict } from '@/lib/districts'
import type { DistrictDraft } from '@/lib/districts'

/** Délai avant l'appel à tout le rôle Défense quand personne n'arrive. */
export const ESCALATION_MS = 60_000

export const COLONIES = 51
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

export type SpotDraft = DistrictDraft & { colony: string }

/** Colonie saisie : entier de 1 à 51, sinon `null`. */
export const readColony = (value: string): number | null => {
  const text = value.trim()
  if (!/^\d+$/u.test(text)) return null
  const number = Number(text)
  return number >= 1 && number <= COLONIES ? number : null
}

export const COLONY_ERROR = `La colonie va de 1 à ${COLONIES}.`

/** Emplacement saisi → corps de la requête, ou le message à montrer. */
export const checkSpot = (
  draft: SpotDraft,
  known: readonly DistrictView[] | null,
): { ok: true; value: RaidBaseInput } | { ok: false; error: string } => {
  const district = checkDistrict(draft, known)
  if (!district.ok) return district
  const colony = readColony(draft.colony)
  if (colony === null) return { ok: false, error: COLONY_ERROR }
  return { ok: true, value: { ...district.value, colony } }
}
