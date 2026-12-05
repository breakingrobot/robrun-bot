// Requêtes des panneaux d'information (suite de `queries.ts`) : textes, salons, acceptations du règlement.

import { queryOptions } from '@tanstack/react-query'

import { api } from './client'
import { g, useGuildMutation } from './queries'
import type { InfoKind, InfoPanels, InfoPanelUpdate } from './types'

export const infoPanelsQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'infos'],
    queryFn: ({ signal }) => api<InfoPanels>('GET', `${g(guildId)}/infos`, { signal }),
  })

export const useSaveInfoPanel = (guildId: string, kind: InfoKind) =>
  useGuildMutation(
    guildId,
    (body: InfoPanelUpdate) => api<InfoPanels>('PUT', `${g(guildId)}/infos/${kind}`, { body }),
    'Panneau enregistré : il se met à jour sur Discord.',
    [['infos']],
  )
