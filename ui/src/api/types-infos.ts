/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : panneaux d'information.
 *
 * GET /api/guilds/:g/infos                          → InfoPanels (`infos.regler`)
 * PUT /api/guilds/:g/infos/:kind  InfoPanelUpdate   → InfoPanels (`infos.regler`, membre du clan)
 */

import type { MemberRef, Role } from './types'

export type InfoKind = 'reglement' | 'aide' | 'recrutement'

/** Textes saisis : un champ vide reprend le texte par défaut du bot. */
export type InfoPanelUpdate = {
  title: string
  body: string
  imageUrl: string
  /** Pied de page : règlement seulement (ignoré ailleurs). */
  footer: string
  /** Recrutement ouvert (ignoré ailleurs). */
  open: boolean
}

export type InfoPanel = InfoPanelUpdate & {
  kind: InfoKind
  label: string
  /** Salon réglé par `/config infos` ; `null` : panneau non publié. */
  channelId: string | null
  channelName: string | null
  defaultTitle: string
  defaultBody: string
  defaultFooter: string | null
  updatedAt: string | null
  updatedBy: MemberRef | null
  /** Un message du panneau existe sur Discord (un problème le laisse en place, pas à jour). */
  published: boolean
  /** Ce qui empêche le bot de publier le panneau dans son salon (droit manquant, refus de Discord) ; `null` : rien. */
  publishProblem: string | null
}

export type InfoAcceptance = { member: MemberRef; acceptedAt: string }

export type InfoPanels = {
  panels: InfoPanel[]
  /** Rôle posé par « J'accepte » ; `null` : aucun rôle posé. */
  acceptRole: Role | null
  acceptances: { total: number; recent: InfoAcceptance[] }
  /** Module ticket configuré : un message privé au bot ouvre un ticket. */
  ticketsEnabled: boolean
}
