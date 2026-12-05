/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : bons plans.
 *
 * GET    /api/guilds/:g/bons-plans                              → BonPlanBoard (`bonplan.proposer`)
 * POST   /api/guilds/:g/bons-plans  BonPlanCreate               → BonPlanView (`bonplan.proposer`, membre du clan)
 * POST   /api/guilds/:g/bons-plans/:plan/decision  BonPlanDecision → BonPlanView (`bonplan.valider`, pas le sien)
 * PUT    /api/guilds/:g/bons-plans/:plan/vote                   → BonPlanView (vote 👍, ou le retire)
 * DELETE /api/guilds/:g/bons-plans/:plan                        → 204 (l'auteur en attente, le staff validé)
 */

import type { MemberRef } from './types'

export type BonPlanCategory = 'argent' | 'braquage' | 'base' | 'combat' | 'astuce'

export type BonPlanStatus = 'en_attente' | 'valide' | 'refuse' | 'retire'

export type BonPlanCategoryInfo = {
  code: BonPlanCategory
  label: string
  emoji: string
}

export type BonPlanView = {
  id: string
  title: string
  body: string
  category: BonPlanCategory
  /** Illustration ou source (https). */
  link: string | null
  status: BonPlanStatus
  author: MemberRef
  createdAt: string
  reviewedBy: MemberRef | null
  reviewedAt: string | null
  /** Motif d'un refus. */
  reviewNote: string | null
  votes: number
  /** La personne connectée a voté 👍. */
  voted: boolean
  /** La personne connectée en est l'auteur. */
  mine: boolean
  canVote: boolean
  canReview: boolean
  canWithdraw: boolean
}

export type BonPlanBoard = {
  /** Validés, les plus utiles d'abord. */
  plans: BonPlanView[]
  /** Propositions de la personne connectée, tous statuts. */
  mine: BonPlanView[]
  /** À relire (vide sans `bonplan.valider`). */
  pending: BonPlanView[]
  categories: BonPlanCategoryInfo[]
  canManage: boolean
  /** Du clan : proposer et voter. */
  canPropose: boolean
}

export type BonPlanCreate = {
  title: string
  body: string
  category: BonPlanCategory
  link: string | null
}

export type BonPlanDecision = {
  verdict: 'valider' | 'refuser'
  reason: string | null
}
