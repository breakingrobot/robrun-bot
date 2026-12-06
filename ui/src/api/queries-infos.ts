// Requêtes des panneaux d'information (suite de `queries.ts`) : textes, salons, acceptations du règlement.

import { queryOptions, useMutation, useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'

import { savedMessage } from '@/lib/infos'

import { api, errorMessage } from './client'
import { g, notify } from './queries'
import type { InfoKind, InfoPanels, InfoPanelUpdate } from './types'

export const infoPanelsQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'infos'],
    queryFn: ({ signal }) => api<InfoPanels>('GET', `${g(guildId)}/infos`, { signal }),
  })

/**
 * La réponse remplace le cache sans rechargement : un refus de Discord n'est connu que d'elle (la lecture ne
 * vérifie que les droits du bot), il doit rester affiché dans le formulaire.
 */
export const useSaveInfoPanel = (guildId: string, kind: InfoKind) => {
  const client = useQueryClient()
  return useMutation({
    mutationFn: (body: InfoPanelUpdate) => api<InfoPanels>('PUT', `${g(guildId)}/infos/${kind}`, { body }),
    onSuccess: (result) => {
      client.setQueryData(infoPanelsQuery(guildId).queryKey, result)
      notify(savedMessage(result, kind))
    },
    onError: (error) => {
      toast.error(errorMessage(error))
    },
  })
}
