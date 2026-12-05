/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : mise à jour en direct et santé du bot.
 */

/**
 * GET /api/guilds/:g/events — flux SSE (`text/event-stream`, membre du serveur) :
 * `event: change`, `data: <sujet>` ; `*` = changements perdus, tout recharger.
 * Jamais de données : l'interface recharge les requêtes du sujet.
 */
export type LiveTopic =
  | 'equipes'
  | 'vocaux'
  | 'cycles'
  | 'steam'
  | 'journal'
  | 'config'
  | 'ops'
  | 'raid'
  | 'cibles'
  | 'clans'
  | 'minuteurs'
  | 'mates'
  | 'sanctions'
  | 'encyclopedie'
  | 'bonsplans'
  | 'annonces'
  | 'infos'

/** GET /api/guilds/:g/health — santé du bot (« Gérer le serveur »). */
export type GuildHealth = {
  version: string
  commit: string | null
  startedAt: string
  uptimeSeconds: number
  databaseBytes: number | null
  /** *Message Content Intent* actif (commandes `!r`, `!close`… dans les fils des tickets). */
  messageContent: boolean
  shards: { id: number; connected: boolean; latencyMs: number | null; seenAt: string }[]
  /** Vue globale : « Gérer le serveur » sur tous les serveurs du bot (erreurs sans serveur comprises). */
  global: boolean
  errors: { at: string; level: 'WARN' | 'ERROR'; target: string; message: string }[]
}
