/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : page publique du clan.
 *
 * GET /api/public/:g                                  → PublicPage (sans connexion ; 404 si désactivée)
 * GET /api/guilds/:g/page-publique                    → PublicPageSettings (`site.page_publique`)
 * PUT /api/guilds/:g/page-publique  PublicPageUpdate  → PublicPageSettings (`site.page_publique`, membre du clan)
 */

import type { MemberRef } from './types'

/** Ce que tout le monde voit : aucune donnée sensible, l'effectif n'est qu'un nombre. */
export type PublicPage = {
  name: string
  logoUrl: string | null
  text: string | null
  /** Membres du clan (rang Soldat et plus) ; `null` : masqué. */
  headcount: number | null
  /** Invitation Discord du bouton « Postuler » ; `null` : pas de bouton. */
  applyUrl: string | null
}

/** Saisie de l'admin : remplace tous les réglages (champ vide : valeur par défaut). */
export type PublicPageUpdate = {
  enabled: boolean
  name: string
  logoUrl: string
  text: string
  showHeadcount: boolean
  applyUrl: string
}

export type PublicPageSettings = PublicPageUpdate & {
  /** Valeurs par défaut : nom et icône du serveur Discord. */
  guildName: string
  guildIconUrl: string | null
  headcount: number
  /** Adresse de la page sur le site (`/clan/:g`). */
  publicPath: string
  updatedAt: string | null
  updatedBy: MemberRef | null
}
