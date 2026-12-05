/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : classements.
 *
 * GET /api/guilds/:g/stats?cycle=<id|tout>     → StatsResponse (`stats.voir`)
 * PUT /api/guilds/:g/stats/prison  JailDeclare → JailDeclared (`stats.declarer`, membre du clan ;
 *                                                pour un autre membre : `stats.gerer`)
 */

import type { MemberRef } from './types'

/** `temps_steam` : temps total relevé sur Steam, quelle que soit la période, sans distinction. */
export type StatsCategory = 'temps_de_jeu' | 'assiduite' | 'defenses' | 'reactivite' | 'prison' | 'temps_steam'

export type StatsCycle = {
  id: string
  /** « Cycle EU-0 1810 · Burning Peak ». */
  label: string
  openedAt: string
  active: boolean
}

export type StatsLine = {
  /** Rang, partagé par les ex æquo (1, 1, 3). */
  rank: number
  member: MemberRef
  /** Secondes (temps de jeu, temps de réponse, temps total Steam), ops, défenses ou années. */
  value: number
  /** « 12 h 05 min », « 4 ops », « 45 s ». */
  display: string
}

export type StatsBoardView = {
  category: StatsCategory
  label: string
  /** Le plus petit est le meilleur (temps de réponse). */
  lowerIsBetter: boolean
  lines: StatsLine[]
}

export type StatsAward = {
  category: StatsCategory
  /** « Rempart », « Éclair »… */
  title: string
  members: MemberRef[]
  display: string
}

export type StatsCollective = {
  opsWon: number
  opsLost: number
  alertsRepelled: number
  alertsRaided: number
  falseAlarms: number
}

export type StatsJail = {
  cycleId: string
  /** Années déclarées ; `null` : rien. */
  years: number | null
  /** Encore déclarable (cycle en cours ou clos depuis moins de 48 h). */
  open: boolean
}

export type StatsResponse = {
  /** Cycle montré ; `null` : tous les temps. */
  cycleId: string | null
  label: string
  /** Début de la période ; `null` : depuis toujours. */
  from: string | null
  to: string
  /** Cycles au choix : en cours, puis les derniers clos. */
  cycles: StatsCycle[]
  boards: StatsBoardView[]
  /** Distinctions du cycle (provisoires tant qu'il est en cours) ; vide pour tous les temps. */
  awards: StatsAward[]
  awardsFinal: boolean
  collective: StatsCollective
  /** Déclaration de prison pour le cycle montré ; `null` pour tous les temps. */
  jail: StatsJail | null
  canDeclare: boolean
  canManage: boolean
  /** Membres actuels du clan, par nom, pour la correction par le staff ; vide sans `stats.gerer`. */
  clanMembers: MemberRef[]
  minDefensesForSpeed: number
}

export type JailDeclare = {
  cycleId: string
  /** 0 à 40 ; 0 efface la déclaration. */
  years: number
  /** Staff (`stats.gerer`) : membre dont on corrige la déclaration ; absent : soi. */
  userId?: string | null
}

export type JailDeclared = { cycleId: string; userId: string; years: number }
