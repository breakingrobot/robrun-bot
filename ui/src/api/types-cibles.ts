/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : cibles de raid.
 *
 * GET  /api/guilds/:g/cibles                                  → CiblesBoard (`cible.voir`)
 * GET  /api/guilds/:g/cibles/:cible/captures/:position        → image (`cible.voir`)
 * PUT  /api/guilds/:g/cibles/:cible  CibleInput               → CibleView (auteur, ou `cible.gerer`)
 * PUT  /api/guilds/:g/cibles/:cible/statut  CibleStatusInput  → CibleView (auteur, ou `cible.gerer`)
 * PUT  /api/guilds/:g/cibles/:cible/interet  CibleInterest    → CibleView (membre du clan)
 * POST /api/guilds/:g/cibles/:cible/op  CibleOpInput          → CibleView (`op.creer`)
 * GET  /api/guilds/:g/cibles.csv                              → CSV (`cible.gerer`, journalisé)
 */

import type { MemberRef } from './types'

export type CibleStatus = 'reperee' | 'planifiee' | 'raidee' | 'vide'

export type CibleView = {
  id: string
  name: string
  district: number
  colony: number
  plot: string | null
  clan: string | null
  notes: string | null
  /** « District 3 · colonie 12 · terrain 7B ». */
  label: string
  status: CibleStatus
  /** Serveur de jeu du cycle où la base a été repérée. */
  serverId: string | null
  /** Positions des captures (1 à 4). */
  captures: number[]
  votes: number
  /** La personne connectée est intéressée. */
  mine: boolean
  /** Op née de la cible. */
  opId: string | null
  /** Fiche dans le forum Discord. */
  threadUrl: string | null
  createdBy: MemberRef
  createdAt: string
  updatedBy: MemberRef
  updatedAt: string
  /** Close au wipe : lecture seule. */
  closedAt: string | null
  /** Corriger la fiche et son statut : du clan, et auteur ou `cible.gerer`. */
  canEdit: boolean
}

export type CiblesBoard = {
  /** Ouvertes d'abord, puis les plus soutenues, la plus récente d'abord. */
  cibles: CibleView[]
  /** `cible.gerer` : toute cible, export. */
  canManage: boolean
  /** `op.creer` (et du clan) : convertir une cible en op. */
  canCreateOp: boolean
}

export type CibleInput = {
  name: string
  district: number
  colony: number
  plot: string
  clan: string
  notes: string
}

export type CibleStatusInput = { status: CibleStatus }

export type CibleInterest = { interested: boolean }

export type CibleOpInput = {
  /** `AAAA-MM-JJ` ; absent : aujourd'hui (heure de Paris). */
  date?: string | null
  /** `HH:MM`, heure de Paris. */
  time: string
}
