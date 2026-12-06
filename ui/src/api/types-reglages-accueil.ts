/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : réglages de l'accueil (bienvenue et départs).
 *
 * GET /api/guilds/:g/config/accueil                → WelcomeSettings (`accueil.regler`)
 * PUT /api/guilds/:g/config/accueil  WelcomeUpdate → WelcomeSettings (`accueil.regler`, journalisé)
 */

/** Saisie de l'admin : remplace tous les réglages (champ vide : non réglé). */
export type WelcomeUpdate = {
  /** Salon des messages de bienvenue ; vide : pas de message de bienvenue. */
  channelId: string
  /** Texte d'introduction ; vide : `defaultText`. */
  text: string
  imageUrl: string
  rulesChannelId: string
  applyChannelId: string
  generalChannelId: string
  /** Salon des messages de départ ; vide : salon de bienvenue. */
  leaveChannelId: string
  leaveEnabled: boolean
}

/** Salon textuel ou d'annonces du serveur. */
export type WelcomeChannel = { id: string; name: string }

export type WelcomeSettings = WelcomeUpdate & {
  defaultText: string
  /** Pour l'aperçu : nom du serveur et nombre de membres. */
  guildName: string
  memberCount: number | null
  /** Salons proposés, dans l'ordre du serveur. */
  channels: WelcomeChannel[]
  updatedAt: string | null
  /** Ce qui empêchera le bot de publier les messages réglés (droits manquants) ; vide : rien à signaler. */
  postProblems: string[]
}
