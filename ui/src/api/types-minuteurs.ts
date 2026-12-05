/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : minuteurs de production.
 *
 * GET    /api/guilds/:g/minuteurs                              → TimerBoard (`minuteur.utiliser`)
 * POST   /api/guilds/:g/minuteurs  TimerCreate                 → TimerView (membre du clan)
 * DELETE /api/guilds/:g/minuteurs/:timer                       → 204 (ses minuteurs)
 * POST   /api/guilds/:g/minuteurs/:timer/relance               → TimerView (ses minuteurs, membre du clan)
 * PUT    /api/guilds/:g/minuteurs/ameliorations  TimerUpgrades → TimerUpgrades (membre du clan)
 * PUT    /api/guilds/:g/minuteurs/reglages/:key  TimerSettingInput → TimerSettingView (`minuteur.regler`)
 */

import type { MemberRef } from './types'

export type TimerKind = 'culture' | 'labo' | 'congelateur' | 'cargo' | 'coffre' | 'blanchiment'

export type TimerView = {
  id: string
  kind: TimerKind
  name: string
  owner: MemberRef
  /** Durée totale. */
  seconds: number
  /** Durée saisie à la main (« Relancer » la garde). */
  custom: boolean
  startedAt: string
  dueAt: string
  /** Message privé d'échéance envoyé : terminé. */
  finishedAt: string | null
  mine: boolean
}

/** Durée d'un type pour la personne connectée. */
export type TimerKindChoice = { kind: TimerKind; label: string; seconds: number }

export type TimerUpgrades = {
  fan: boolean
  pump: boolean
  uvLamp: boolean
  /** Réacteur du labo, 1 à 3. */
  reactor: number
  /** Outils d'ouverture, 0 à 3. */
  tools: number
}

export type TimerSettingUnit = 'minutes' | 'percent'

export type TimerSettingView = {
  key: string
  label: string
  unit: TimerSettingUnit
  value: number
  defaultValue: number
  min: number
  max: number
}

export type TimerBoard = {
  /** En cours, puis terminés (gardés deux jours). */
  mine: TimerView[]
  /** En cours de tout le clan, le plus proche d'abord. */
  clan: TimerView[]
  kinds: TimerKindChoice[]
  upgrades: TimerUpgrades
  settings: TimerSettingView[]
  canManage: boolean
  maxActive: number
}

export type TimerCreate = { kind: TimerKind; name?: string; minutes?: number }
export type TimerSettingInput = { value: number }
