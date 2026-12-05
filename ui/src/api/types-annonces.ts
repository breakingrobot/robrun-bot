/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : annonces Steam du jeu.
 *
 * GET /api/guilds/:g/annonces                                  → AnnoncesBoard (`annonces.voir`)
 * PUT /api/guilds/:g/annonces/:annonce/resume  AnnonceSummaryInput → AnnonceView (`annonces.gerer`, membre du clan)
 */

import type { MemberRef } from './types'

/** `a_publier` : relevée, pas encore publiée ; `historique` : antérieure au réglage du salon. */
export type AnnonceStatus = 'a_publier' | 'publiee' | 'historique'

export type AnnonceView = {
  id: string
  title: string
  /** Annonce sur Steam. */
  url: string
  author: string
  publishedAt: string
  status: AnnonceStatus
  /** Message publié sur Discord. */
  messageUrl: string | null
  /** Patch note convertie, HTML assaini par le serveur. */
  bodyHtml: string
  imageUrl: string | null
  /** Résumé d'un Lead. */
  summary: string | null
  summaryBy: MemberRef | null
  summaryAt: string | null
}

export type AnnoncesBoard = {
  /** La plus récente d'abord. */
  items: AnnonceView[]
  /** `annonces.gerer` et du clan : rédiger les résumés. */
  canManage: boolean
  /** Un salon de publication est réglé (sinon rien n'est relevé). */
  channelConfigured: boolean
}

/** Vide : retire le résumé. */
export type AnnonceSummaryInput = { summary: string }
