/**
 * Contrat de l'API (suite de `types.ts`, mêmes conventions) : notifications personnelles.
 *
 * GET    /api/guilds/:g/notifications                                   → NotificationSettings (`notifications.regler`)
 * PUT    /api/guilds/:g/notifications/types/:kind  NotificationChoiceInput → NotificationSettings (membre du clan)
 * PUT    /api/guilds/:g/notifications/silence  QuietHoursView           → NotificationSettings (membre du clan)
 * DELETE /api/guilds/:g/notifications/silence                           → NotificationSettings (membre du clan)
 * PUT    /api/guilds/:g/notifications/defauts/:kind  NotificationChoiceInput → NotificationSettings
 *        (`notifications.defauts`, journalisé)
 */

/** Message privé, mention dans le salon du module, ou rien. */
export type NotificationDelivery = 'dm' | 'mention' | 'off'

export type NotificationKindView = {
  /** `raid`, `equipe_en_jeu`, `rappel_wipe`, `rappel_op` ; plus tard `minuteur`, `mates`. */
  kind: string
  label: string
  description: string
  /** Imposé (rappels d'op) : toujours en message privé, ne se règle pas. */
  imposed: boolean
  /** `null` : suit le défaut du serveur. */
  choice: NotificationDelivery | null
  /** `null` : défaut d'usine. */
  staffDefault: NotificationDelivery | null
  factoryDefault: NotificationDelivery
  /** Ce qui s'applique hors heures de silence. */
  effective: NotificationDelivery
}

/** Heures de silence, heure de Paris (« 23:00 » → « 07:30 », fin exclue). */
export type QuietHoursView = { start: string; end: string }

export type NotificationSettings = {
  kinds: NotificationKindView[]
  quiet: QuietHoursView | null
  /** Membre du clan : peut enregistrer ses réglages. */
  canAdjust: boolean
  canEditDefaults: boolean
}

export type NotificationChoiceInput = { delivery: NotificationDelivery | null }
