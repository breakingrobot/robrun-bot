/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : alerte raid.
 *
 * GET  /api/guilds/:g/raid                                   → RaidBoard (`raid.alerter`)
 * PUT  /api/guilds/:g/raid/bases/:team  RaidBaseInput        → RaidBaseView (titulaire de l'équipe, ou `raid.gerer`)
 * POST /api/guilds/:g/raid/alertes  RaidAlertCreate          → RaidAlertView (`raid.alerter`, membre du clan)
 * PUT  /api/guilds/:g/raid/alertes/:alert/arrive             → RaidAlertView (« J'arrive »)
 * POST /api/guilds/:g/raid/alertes/:alert/cloture  RaidAlertClose → RaidAlertView (lanceur, défenseur, `raid.gerer`)
 * PUT  /api/guilds/:g/raid/defense  RaidDefense              → RaidDefense (rôle Défense de la personne)
 * GET  /api/guilds/:g/raid/districts                         → DistrictList (`raid.alerter` ou `cible.voir`)
 * PUT  /api/guilds/:g/raid/districts/:district  DistrictInput → DistrictCorrection (`raid.districts`)
 * DELETE /api/guilds/:g/raid/districts/:district             → 204 (`raid.districts`, district inutilisé)
 */

import type { MemberRef } from './types'

export type RaidOutcome = 'repousse' | 'raidee' | 'fausse_alerte'

/** District nommé, tel qu'affiché en jeu. */
export type DistrictView = {
  id: string
  name: string
  /** 1 à 3 (T1 à T3). */
  tier: number
  /** « Fall Rock T2 ». */
  label: string
}

export type DistrictEntry = DistrictView & {
  /** Bases d'équipe (tous cycles) placées dans ce district. */
  bases: number
  /** `null` sans `cible.voir`. */
  cibles: number | null
  /** Premier déclarant, qui a fixé le niveau ; pour le staff (`raid.districts`) seulement. */
  createdBy: MemberRef | null
}

export type DistrictList = {
  /** Par nom. */
  districts: DistrictEntry[]
  /** `raid.districts` : corriger, fusionner, retirer. */
  canManage: boolean
}

/** Sans `tier`, le niveau ne change pas (en fusion, celui du district gardé). */
export type DistrictInput = { name: string; tier?: number | null }

export type DistrictCorrection = {
  district: DistrictView
  /** Le nom était celui d'un autre district : bases et cibles y sont passées. */
  merged: boolean
  /** Faux si rien ne changeait (ni écriture ni journal). */
  changed: boolean
}

export type RaidBaseView = {
  id: string
  teamId: string
  teamName: string
  /** `null` : base déclarée avant les districts nommés (voir `label`). */
  district: DistrictView | null
  colony: number
  /** « Fall Rock T2 · colonie 12 » (« District 3 · colonie 12 » pour une ancienne base). */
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

/** District « Fall Rock » (ou « Fall Rock T2 ») ; `tier` obligatoire pour un district nouveau. */
export type RaidBaseInput = { district: string; tier?: number | null; colony: number }
export type RaidAlertCreate = { baseId: string }
export type RaidAlertClose = { outcome: RaidOutcome; attacker?: string | null }
export type RaidDefense = { active: boolean }
