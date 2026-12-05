/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : recherche de mates.
 *
 * GET    /api/guilds/:g/mates                                      → MatesBoard (`mates.chercher`)
 * POST   /api/guilds/:g/mates/recherches  MatesSearchCreate        → MatesSearchView (`mates.chercher`, membre du clan)
 * PUT    /api/guilds/:g/mates/recherches/:search/place             → MatesSearchView (prendre une place)
 * DELETE /api/guilds/:g/mates/recherches/:search/place             → MatesSearchView (rendre sa place)
 * POST   /api/guilds/:g/mates/recherches/:search/cloture           → MatesSearchView (lanceur, ou `mates.gerer`)
 * PUT    /api/guilds/:g/mates/abonnements  MatesSubscriptions      → MatesSubscriptions (activités suivies)
 */

import type { MemberRef } from './types'

export type MatesActivity = {
  code: string
  label: string
  emoji: string
  /** Taille habituelle du groupe, lanceur compris. */
  size: number
}

/** Des places restent, groupe complet, ou close (à la main, expirée, retirée du tableau). */
export type MatesStatus = 'ouverte' | 'complete' | 'close'

export type MatesSearchView = {
  id: string
  /** Code de l'activité. */
  activity: string
  /** « 💰 Braquage ». */
  title: string
  size: number
  note: string | null
  host: MemberRef
  /** Lanceur d'abord, puis dans l'ordre d'arrivée. */
  members: MemberRef[]
  status: MatesStatus
  createdAt: string
  /** Fin de la recherche si le groupe n'est pas complet d'ici là. */
  expiresAt: string
  filledAt: string | null
  voiceChannelId: string | null
  messageUrl: string | null
  closedAt: string | null
  /** `null` avec `closedAt` : close d'office. */
  closedBy: MemberRef | null
  mine: boolean
  canJoin: boolean
  canLeave: boolean
  canClose: boolean
}

export type MatesBoard = {
  activities: MatesActivity[]
  groupMin: number
  groupMax: number
  /** Recherches en cours ou groupes formés, la plus récente d'abord. */
  active: MatesSearchView[]
  history: MatesSearchView[]
  /** Recherche en cours de la personne (une seule à la fois). */
  mySearchId: string | null
  /** Codes des activités suivies. */
  subscriptions: string[]
  /** Joueurs en jeu sans équipe connectée. */
  suggestions: MemberRef[]
  canManage: boolean
}

export type MatesSearchCreate = { activity: string; size?: number | null; note?: string | null }
export type MatesSubscriptions = { activities: string[] }
