// Requêtes des classements (suite de `queries.ts`) : classements d'une période, déclaration des années de prison.

import { queryOptions } from '@tanstack/react-query'

import { api } from './client'
import { g, useGuildMutation } from './queries'
import type { JailDeclare, JailDeclared, StatsResponse } from './types'

/** `cycle` : identifiant, `tout` pour tous les temps, absent pour le cycle par défaut. */
export const statsQuery = (guildId: string, cycle?: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'stats', cycle ?? 'defaut'],
    queryFn: ({ signal }) =>
      api<StatsResponse>('GET', `${g(guildId)}/stats${cycle ? `?cycle=${encodeURIComponent(cycle)}` : ''}`, {
        signal,
      }),
  })

export const useDeclareJail = (guildId: string) =>
  useGuildMutation(
    guildId,
    (body: JailDeclare) => api<JailDeclared>('PUT', `${g(guildId)}/stats/prison`, { body }),
    ({ years }) =>
      years === 0
        ? 'Déclaration effacée.'
        : `${years} an${years > 1 ? 's' : ''} de prison déclaré${years > 1 ? 's' : ''}.`,
    [['stats']],
  )
