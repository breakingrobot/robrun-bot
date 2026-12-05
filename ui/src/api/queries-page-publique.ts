// Requêtes de la page publique du clan (suite de `queries.ts`) : lecture publique, réglages, enregistrement.

import { queryOptions } from '@tanstack/react-query'

import { api } from './client'
import { g, useGuildMutation } from './queries'
import type { PublicPage, PublicPageSettings, PublicPageUpdate } from './types'

/** Lecture sans connexion : hors des clés `['guild', …]` (aucun droit en jeu). */
export const publicPageQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['public', guildId],
    queryFn: ({ signal }) => api<PublicPage>('GET', `/public/${encodeURIComponent(guildId)}`, { signal }),
    retry: false,
  })

export const publicPageSettingsQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'page-publique'],
    queryFn: ({ signal }) => api<PublicPageSettings>('GET', `${g(guildId)}/page-publique`, { signal }),
  })

export const useSavePublicPage = (guildId: string) =>
  useGuildMutation(
    guildId,
    (body: PublicPageUpdate) => api<PublicPageSettings>('PUT', `${g(guildId)}/page-publique`, { body }),
    (saved) => (saved.enabled ? 'Page publique enregistrée et publiée.' : 'Page publique enregistrée (non publiée).'),
    [['page-publique']],
  )
