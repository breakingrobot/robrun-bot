// Requêtes des notifications personnelles (suite de `queries.ts`) : réglages, heures de silence, défauts du staff.

import { queryOptions } from '@tanstack/react-query'

import { api } from './client'
import { g, useGuildMutation } from './queries'
import type { NotificationDelivery, NotificationSettings, QuietHoursView } from './types'

const id = encodeURIComponent

export const notificationsQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'notifications'],
    queryFn: ({ signal }) => api<NotificationSettings>('GET', `${g(guildId)}/notifications`, { signal }),
  })

type KindChange = { kind: string; delivery: NotificationDelivery | null }

export const useSetNotificationChoice = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ kind, delivery }: KindChange) =>
      api<NotificationSettings>('PUT', `${g(guildId)}/notifications/types/${id(kind)}`, { body: { delivery } }),
    'Notification réglée.',
    [['notifications']],
  )

export const useSetQuietHours = (guildId: string) =>
  useGuildMutation(
    guildId,
    (quiet: QuietHoursView | null) =>
      quiet
        ? api<NotificationSettings>('PUT', `${g(guildId)}/notifications/silence`, { body: quiet })
        : api<NotificationSettings>('DELETE', `${g(guildId)}/notifications/silence`),
    (_, quiet) => (quiet ? 'Heures de silence enregistrées.' : 'Heures de silence retirées.'),
    [['notifications']],
  )

export const useSetNotificationDefault = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ kind, delivery }: KindChange) =>
      api<NotificationSettings>('PUT', `${g(guildId)}/notifications/defauts/${id(kind)}`, { body: { delivery } }),
    'Défaut du serveur enregistré.',
    [['notifications']],
  )
