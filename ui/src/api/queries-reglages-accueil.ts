// Requêtes des réglages de l'accueil (suite de `queries.ts`) : lecture et enregistrement.

import { queryOptions } from '@tanstack/react-query'

import { savedWelcomeMessage } from '@/lib/reglages-accueil'

import { api } from './client'
import { g, useGuildMutation } from './queries'
import type { WelcomeSettings, WelcomeUpdate } from './types'

/** Sous la clé `config` : un réglage modifié depuis Discord (`/config accueil`) rafraîchit la page. */
export const welcomeSettingsQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'config', 'accueil'],
    queryFn: ({ signal }) => api<WelcomeSettings>('GET', `${g(guildId)}/config/accueil`, { signal }),
  })

export const useSaveWelcomeSettings = (guildId: string) =>
  useGuildMutation(
    guildId,
    (body: WelcomeUpdate) => api<WelcomeSettings>('PUT', `${g(guildId)}/config/accueil`, { body }),
    savedWelcomeMessage,
    [['config']],
  )
