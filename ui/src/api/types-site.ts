/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : mise à jour en direct et santé du bot.
 */

/**
 * GET /api/guilds/:g/events — flux SSE (`text/event-stream`, membre du serveur) :
 * `event: change`, `data: <sujet>` ; `*` = changements perdus, tout recharger.
 * Jamais de données : l'interface recharge les requêtes du sujet.
 */
export type LiveTopic = 'equipes' | 'vocaux' | 'cycles' | 'steam' | 'journal' | 'config'

/** GET /api/guilds/:g/health?jours — santé du bot (« Gérer le serveur »). */
export type GuildHealth = {
  version: string
  commit: string | null
  startedAt: string
  uptimeSeconds: number
  databaseBytes: number | null
  messageContent: boolean
  shards: { id: number; connected: boolean; latencyMs: number | null; seenAt: string }[]
  /** Jours sans mouvement avant l'alerte « webhook silencieux » (7 par défaut). */
  silentDays: number
  channels: {
    channelId: string
    name: string | null
    accessible: boolean
    webhooks: number
    lastMovementAt: string | null
    lastCatchUpAt: string | null
    lastCatchUpOk: boolean | null
    silent: boolean
  }[]
  /** Vue globale : « Gérer le serveur » sur tous les serveurs du bot (erreurs sans serveur comprises). */
  global: boolean
  errors: { at: string; level: 'WARN' | 'ERROR'; target: string; message: string }[]
}
