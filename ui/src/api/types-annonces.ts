/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : annonces Steam du jeu.
 *
 * GET /api/guilds/:g/annonces                                  → AnnoncesBoard (`annonces.voir`)
 * PUT /api/guilds/:g/annonces/:annonce/resume  AnnonceSummaryInput → AnnonceView (`annonces.gerer`, membre du clan)
 * POST /api/guilds/:g/annonces/publier          StaffAnnonceInput → 201 StaffAnnonceView (`annonces.publier`, membre du clan)
 */

import type { MemberRef, Role } from './types'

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
  /** `annonces.publier` et du clan : publier une annonce du staff. */
  canPublish: boolean
  /** Salons où le bot peut publier (vide sans `canPublish`). */
  publishChannels: ChannelRef[]
  /** Rôles mentionnables proposés à la mention, hors rôles gérés (vide sans `canPublish`). */
  mentionRoles: Role[]
  /** Annonces du staff des salons que la personne voit, la plus récente d'abord. */
  staffItems: StaffAnnonceView[]
}

/** Vide : retire le résumé. */
export type AnnonceSummaryInput = { summary: string }

/** Salon Discord. */
export type ChannelRef = { id: string; name: string }

/** Annonce libre du staff, publiée par le bot. */
export type StaffAnnonceView = {
  id: string
  title: string
  /** Texte rendu (markdown Discord), HTML assaini par le serveur. */
  bodyHtml: string
  /** Couleur du bandeau (0xRRGGBB). */
  color: number
  imageUrl: string | null
  /** `@here`, `@everyone`, `@Rôle` ; `null` : aucune mention. */
  mention: string | null
  channelId: string
  channelName: string | null
  messageUrl: string
  author: MemberRef
  postedAt: string
}

/** Qui l'annonce pingue : personne par défaut. */
export type StaffMention = 'aucune' | 'here' | 'everyone' | 'role'

export type StaffAnnonceInput = {
  channelId: string
  /** 256 caractères au plus. */
  title: string
  /** Markdown Discord, 4000 caractères au plus. */
  text: string
  /** Nom d'une couleur proposée ou `#RRGGBB` ; vide : bleu. */
  color: string
  /** `https://…` ; vide : pas d'image. */
  imageUrl: string
  mention: StaffMention
  /** Rôle mentionné avec `mention: 'role'`. */
  roleId: string | null
}
