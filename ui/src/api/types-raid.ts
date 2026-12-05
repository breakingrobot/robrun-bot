/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : alerte raid.
 *
 * GET  /api/guilds/:g/raid                                   → RaidBoard (`raid.alerter`)
 * PUT  /api/guilds/:g/raid/bases/:team  RaidBaseInput        → RaidBaseView (titulaire de l'équipe, ou `raid.gerer`)
 * POST /api/guilds/:g/raid/alertes  RaidAlertCreate          → RaidAlertView (`raid.alerter`, membre du clan)
 * PUT  /api/guilds/:g/raid/alertes/:alert/arrive             → RaidAlertView (« J'arrive »)
 * POST /api/guilds/:g/raid/alertes/:alert/cloture  RaidAlertClose → RaidAlertView (lanceur, défenseur, `raid.gerer`)
 * PUT  /api/guilds/:g/raid/defense  RaidDefense              → RaidDefense (rôle Défense de la personne)
 */

import type { MemberRef } from './types'

export type RaidOutcome = 'repousse' | 'raidee' | 'fausse_alerte'

export type RaidBaseView = {
  id: string
  teamId: string
  teamName: string
  district: number
  colony: number
  plot: string
  /** « District 3 · colonie 12 · terrain 7B ». */
  label: string
  updatedBy: MemberRef
  updatedAt: string
}

export type RaidAlertView = {
  id: string
  /** Base visée ; `null` si l'équipe a disparu depuis. */
  baseId: string | null
  teamName: string
  baseLabel: string
  raisedBy: MemberRef
  raisedAt: string
  /** Défenseurs en jeu prévenus en premier. */
  warnedCount: number
  /** Appel à tout le rôle Défense. */
  escalatedAt: string | null
  voiceChannelId: string | null
  messageUrl: string | null
  /** « J'arrive », dans l'ordre des réponses. */
  responders: MemberRef[]
  mine: boolean
  canClose: boolean
  closedAt: string | null
  /** `null` avec `closedAt` : close d'office au bout de 2 h. */
  closedBy: MemberRef | null
  outcome: RaidOutcome | null
  attacker: string | null
}

export type RaidTeamChoice = { id: string; name: string }

export type RaidLimits = { baseCooldownMinutes: number; hourlyLimit: number }

export type RaidBoard = {
  bases: RaidBaseView[]
  open: RaidAlertView[]
  history: RaidAlertView[]
  /** Bases de l'équipe de la personne. */
  myBaseIds: string[]
  /** Équipes dont la personne peut déclarer la base. */
  teams: RaidTeamChoice[]
  canManage: boolean
  /** `null` : aucun rôle Défense réglé. */
  defense: boolean | null
  limits: RaidLimits
}

export type RaidBaseInput = { district: number; colony: number; plot: string }
export type RaidAlertCreate = { baseId: string }
export type RaidAlertClose = { outcome: RaidOutcome; attacker?: string | null }
export type RaidDefense = { active: boolean }
