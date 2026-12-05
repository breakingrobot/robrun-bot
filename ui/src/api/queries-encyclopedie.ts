// Requêtes de l'encyclopédie (suite de `queries.ts`) : fiches et barème, corrections.

import { queryOptions } from '@tanstack/react-query'

import { api } from './client'
import { g, useGuildMutation } from './queries'
import type { BaremeInput, BaremeView, EncyclopediePage, FicheInput, FicheView } from './types'

const id = encodeURIComponent

export const encyclopedieQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'encyclopedie'],
    queryFn: ({ signal }) => api<EncyclopediePage>('GET', `${g(guildId)}/encyclopedie`, { signal }),
  })

export const useSaveFiche = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ ficheId, body }: { ficheId: string | null; body: FicheInput }) =>
      ficheId
        ? api<FicheView>('PUT', `${g(guildId)}/encyclopedie/fiches/${id(ficheId)}`, { body })
        : api<FicheView>('POST', `${g(guildId)}/encyclopedie/fiches`, { body }),
    (fiche) => `Fiche « ${fiche.name} » enregistrée.`,
    [['encyclopedie']],
  )

export const useDeleteFiche = (guildId: string) =>
  useGuildMutation(
    guildId,
    (fiche: FicheView) => api<void>('DELETE', `${g(guildId)}/encyclopedie/fiches/${id(fiche.id)}`),
    (_, fiche) => `Fiche « ${fiche.name} » supprimée.`,
    [['encyclopedie']],
  )

export const useSaveBareme = (guildId: string) =>
  useGuildMutation(
    guildId,
    (body: BaremeInput) => api<BaremeView>('PUT', `${g(guildId)}/encyclopedie/bareme`, { body }),
    'Barème enregistré.',
    [['encyclopedie']],
  )
