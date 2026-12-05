// Requêtes des annonces Steam (suite de `queries.ts`) : historique, résumé d'un Lead.

import { queryOptions } from '@tanstack/react-query'

import { api } from './client'
import { g, useGuildMutation } from './queries'
import type { AnnonceSummaryInput, AnnonceView, AnnoncesBoard } from './types'

const id = encodeURIComponent

export const annoncesQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'annonces', 'list'],
    queryFn: ({ signal }) => api<AnnoncesBoard>('GET', `${g(guildId)}/annonces`, { signal }),
  })

export const useSummarizeAnnonce = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ annonceId, body }: { annonceId: string; body: AnnonceSummaryInput }) =>
      api<AnnonceView>('PUT', `${g(guildId)}/annonces/${id(annonceId)}/resume`, { body }),
    (annonce) => (annonce.summary ? `Résumé enregistré : ${annonce.title}.` : `Résumé retiré : ${annonce.title}.`),
    [['annonces']],
  )
