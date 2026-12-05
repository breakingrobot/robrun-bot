/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : sanctions.
 *
 * GET  /api/guilds/:g/sanctions?membre=  → SanctionBoard (`sanction.voir` ou rôle Modo)
 * POST /api/guilds/:g/sanctions  SanctionCreate             → SanctionView (`sanction.gerer` ou rôle Modo, membre du clan)
 * POST /api/guilds/:g/sanctions/:id/levee  SanctionLift     → SanctionView (idem ; jamais une sanction qui vous vise)
 */

import type { MemberRef } from './types'

export type SanctionKind = 'avertissement' | 'note'

export type SanctionView = {
  id: string
  member: MemberRef
  kind: SanctionKind
  reason: string
  author: MemberRef
  createdAt: string
  /** Avertissement : message privé remis (`true`), refusé (`false`), pas envoyé (`null`). */
  notified: boolean | null
  liftedAt: string | null
  liftedBy: MemberRef | null
  liftReason: string | null
  /** La personne connectée peut lever cette sanction. */
  canLift: boolean
}

/** Décompte d'un membre sanctionné. */
export type SanctionMemberView = {
  member: MemberRef
  activeWarnings: number
  notes: number
  lifted: number
  lastAt: string
}

export type SanctionBoard = {
  /** Avertir, noter, lever. */
  canManage: boolean
  /** Membres sanctionnés, du plus récemment sanctionné au plus ancien. Aucune exclusion automatique. */
  members: SanctionMemberView[]
  /** Sanctions du membre demandé, sinon les plus récentes du serveur. */
  sanctions: SanctionView[]
  /** Membres du clan qu'on peut sanctionner (soi-même exclu) ; vide sans droit de gérer. */
  candidates: MemberRef[]
}

export type SanctionCreate = {
  userId: string
  kind: SanctionKind
  /** 1 000 caractères au plus. */
  reason: string
  /** Avertissement : prévenir le membre en message privé. Ignoré pour une note. */
  notify: boolean
}

export type SanctionLift = {
  /** 500 caractères au plus. */
  reason?: string | null
}
