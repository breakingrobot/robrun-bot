// Notifications personnelles : libellés et vérification des heures de silence, comme le bot
// (src/modules/notifications/mod.rs) pour refuser une saisie avant l'envoi.

import type { NotificationDelivery, NotificationKindView } from '@/api/types'

export const DELIVERIES: readonly NotificationDelivery[] = ['dm', 'mention', 'off']

const LABELS: Record<NotificationDelivery, string> = { dm: 'Message privé', mention: 'Mention', off: 'Rien' }

export const deliveryLabel = (delivery: NotificationDelivery) => LABELS[delivery]

/** D'où vient la façon de prévenir qui s'applique. */
export const kindSource = (kind: NotificationKindView): string => {
  if (kind.imposed) return 'Imposé : toujours en message privé'
  if (kind.choice !== null) return 'Votre choix'
  if (kind.staffDefault !== null) return 'Défaut du serveur'
  return 'Défaut d’usine'
}

/** « 7:30 », « 07:30 » ou « 7h30 » → minutes depuis minuit ; `null` si invalide. */
export const parseClock = (raw: string): number | null => {
  const groups = /^(?<hours>\d{1,2})[:hH](?<minutes>\d{2})$/u.exec(raw.trim())?.groups
  if (!groups) return null
  const [hours, minutes] = [Number(groups['hours']), Number(groups['minutes'])]
  return hours < 24 && minutes < 60 ? hours * 60 + minutes : null
}

/** Erreur d'une saisie d'heures de silence, ou `null` si elle convient. */
export const quietError = (start: string, end: string): string | null => {
  const [from, to] = [parseClock(start), parseClock(end)]
  if (from === null || to === null) return 'Indiquez les heures au format HH:MM (heure de Paris), par exemple 23:00.'
  if (from === to) return 'Le début et la fin des heures de silence doivent différer.'
  return null
}
