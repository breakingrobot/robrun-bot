// Requêtes de la recherche de mates (suite de `queries.ts`) : tableau, lancer, place, clôture, abonnements.

import { queryOptions } from '@tanstack/react-query'

import { api } from './client'
import { g, useGuildMutation } from './queries'
import type { MatesBoard, MatesSearchCreate, MatesSearchView, MatesSubscriptions } from './types'

const id = encodeURIComponent

export const matesQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'mates', 'board'],
    queryFn: ({ signal }) => api<MatesBoard>('GET', `${g(guildId)}/mates`, { signal }),
    // Joueurs en jeu et recherches expirées changent sans action sur le site : relecture régulière.
    refetchInterval: 60_000,
  })

export const useLaunchMatesSearch = (guildId: string) =>
  useGuildMutation(
    guildId,
    (body: MatesSearchCreate) => api<MatesSearchView>('POST', `${g(guildId)}/mates/recherches`, { body }),
    (search) => `Recherche lancée : ${search.title}. Les abonnés de l’activité sont appelés.`,
    [['mates']],
  )

export const useJoinMatesSearch = (guildId: string) =>
  useGuildMutation(
    guildId,
    (searchId: string) =>
      api<MatesSearchView>('PUT', `${g(guildId)}/mates/recherches/${id(searchId)}/place`, { body: {} }),
    (search) =>
      search.status === 'complete' ? `Groupe complet : ${search.title} !` : `Vous rejoignez ${search.title}.`,
    [['mates']],
  )

export const useLeaveMatesSearch = (guildId: string) =>
  useGuildMutation(
    guildId,
    (searchId: string) => api<MatesSearchView>('DELETE', `${g(guildId)}/mates/recherches/${id(searchId)}/place`),
    (search) => `Vous quittez ${search.title}.`,
    [['mates']],
  )

export const useCloseMatesSearch = (guildId: string) =>
  useGuildMutation(
    guildId,
    (searchId: string) =>
      api<MatesSearchView>('POST', `${g(guildId)}/mates/recherches/${id(searchId)}/cloture`, { body: {} }),
    (search) => `Recherche close : ${search.title}.`,
    [['mates']],
  )

export const useSetMatesSubscriptions = (guildId: string) =>
  useGuildMutation(
    guildId,
    (activities: string[]) =>
      api<MatesSubscriptions>('PUT', `${g(guildId)}/mates/abonnements`, { body: { activities } }),
    ({ activities }) =>
      activities.length === 0 ? 'Plus aucun abonnement.' : 'Abonnements enregistrés : vous serez appelé.',
    [['mates']],
  )
