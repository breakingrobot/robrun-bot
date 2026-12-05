// Requêtes des clans adverses (suite de `queries.ts`) : liste, fiche, ajout et modification, statut, notes,
// affrontements saisis.

import { queryOptions } from '@tanstack/react-query'

import { api } from './client'
import { g, useGuildMutation } from './queries'
import type {
  ClanBoard,
  ClanClashInput,
  ClanClashView,
  ClanDetailView,
  ClanEdit,
  ClanInput,
  ClanNoteView,
  ClanStatus,
  ClanView,
} from './types'

const id = encodeURIComponent

export const clansQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'clans', 'list'],
    queryFn: ({ signal }) => api<ClanBoard>('GET', `${g(guildId)}/clans`, { signal }),
  })

export const clanQuery = (guildId: string, clanId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'clans', 'detail', clanId],
    queryFn: ({ signal }) => api<ClanDetailView>('GET', `${g(guildId)}/clans/${id(clanId)}`, { signal }),
  })

export const useCreateClan = (guildId: string) =>
  useGuildMutation(
    guildId,
    (body: ClanInput) => api<ClanView>('POST', `${g(guildId)}/clans`, { body }),
    (clan) => `${clan.name} ajouté à la liste.`,
    [['clans']],
  )

export const useEditClan = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ clanId, body }: { clanId: string; body: ClanEdit }) =>
      api<ClanView>('PUT', `${g(guildId)}/clans/${id(clanId)}`, { body }),
    (clan) => `Fiche de ${clan.name} enregistrée.`,
    [['clans']],
  )

export const useSetClanStatus = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ clanId, status }: { clanId: string; status: ClanStatus }) =>
      api<ClanView>('PUT', `${g(guildId)}/clans/${id(clanId)}/statut`, { body: { status } }),
    (clan) => `Statut de ${clan.name} enregistré.`,
    [['clans']],
  )

export const useDeleteClan = (guildId: string) =>
  useGuildMutation(
    guildId,
    (clanId: string) => api<null>('DELETE', `${g(guildId)}/clans/${id(clanId)}`),
    'Clan retiré de la liste.',
    [['clans']],
  )

export const useAddClanNote = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ clanId, body }: { clanId: string; body: string }) =>
      api<ClanNoteView>('POST', `${g(guildId)}/clans/${id(clanId)}/notes`, { body: { body } }),
    'Note ajoutée.',
    [['clans']],
  )

export const useDeleteClanNote = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ clanId, noteId }: { clanId: string; noteId: string }) =>
      api<null>('DELETE', `${g(guildId)}/clans/${id(clanId)}/notes/${id(noteId)}`),
    'Note retirée.',
    [['clans']],
  )

export const useAddClanClash = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ clanId, body }: { clanId: string; body: ClanClashInput }) =>
      api<ClanClashView>('POST', `${g(guildId)}/clans/${id(clanId)}/affrontements`, { body }),
    'Affrontement noté.',
    [['clans']],
  )

export const useDeleteClanClash = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ clanId, clashId }: { clanId: string; clashId: string }) =>
      api<null>('DELETE', `${g(guildId)}/clans/${id(clanId)}/affrontements/${id(clashId)}`),
    'Affrontement retiré.',
    [['clans']],
  )
