// Requêtes TanStack Query : une fabrique d'options par route de l'API (voir types.ts).

import { keepPreviousData, queryOptions, useMutation, useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'

import { api, errorMessage } from './client'
import type {
  ConfigStatus,
  JournalResponse,
  Me,
  PermissionsResponse,
  PermissionsUpdate,
  TicketLog,
  TicketStats,
  TicketsResponse,
} from './types'

export const g = (guildId: string) => `/guilds/${encodeURIComponent(guildId)}`

export const meQuery = queryOptions({
  queryKey: ['me'],
  queryFn: ({ signal }) => api<Me>('GET', '/me', { signal }),
  staleTime: 60_000,
})

export const journalQuery = (guildId: string, action: string | undefined, page: number) =>
  queryOptions({
    queryKey: ['guild', guildId, 'journal', action ?? '', page],
    queryFn: ({ signal }) => api<JournalResponse>('GET', `${g(guildId)}/journal`, { query: { action, page }, signal }),
    placeholderData: keepPreviousData,
  })

export const permissionsQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'permissions'],
    queryFn: ({ signal }) => api<PermissionsResponse>('GET', `${g(guildId)}/permissions`, { signal }),
  })

export const configQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'config'],
    queryFn: ({ signal }) => api<ConfigStatus>('GET', `${g(guildId)}/config`, { signal }),
  })

export const ticketsQuery = (query: { q?: string; status?: string }, page: number) =>
  queryOptions({
    queryKey: ['tickets', query, page],
    queryFn: ({ signal }) => api<TicketsResponse>('GET', '/tickets', { query: { ...query, page }, signal }),
    placeholderData: keepPreviousData,
  })

export const ticketStaffQuery = queryOptions({
  queryKey: ['tickets', 'staff'],
  queryFn: ({ signal }) => api<TicketStats>('GET', '/tickets/staff', { signal }),
})

export const ticketLogQuery = (threadId: string) =>
  queryOptions({
    queryKey: ['log', threadId],
    queryFn: ({ signal }) => api<TicketLog>('GET', `/logs/${encodeURIComponent(threadId)}`, { signal }),
  })

// ---------------------------------------------------------------------------
// Écritures

/** Mutation commune : message de succès en toast, erreurs du serveur en toast, invalidation du serveur. */
/** Message après une écriture : succès, ou avertissement (enregistré, mais quelque chose reste à corriger). */
export type Outcome = string | { warning: string }

/** Toast de succès, ou d'avertissement. */
export const notify = (outcome: Outcome) => {
  if (typeof outcome === 'string') toast.success(outcome)
  else toast.warning(outcome.warning)
}

export const useGuildMutation = <TVars, TResult>(
  guildId: string,
  run: (vars: TVars) => Promise<TResult>,
  success: Outcome | ((result: TResult, vars: TVars) => Outcome),
  invalidate: string[][],
) => {
  const client = useQueryClient()
  return useMutation({
    mutationFn: run,
    onSuccess: async (result, vars) => {
      notify(typeof success === 'function' ? success(result, vars) : success)
      await Promise.all(invalidate.map((key) => client.invalidateQueries({ queryKey: ['guild', guildId, ...key] })))
    },
    onError: (error) => {
      toast.error(errorMessage(error))
    },
  })
}

export const useSavePermissions = (guildId: string) =>
  useGuildMutation(
    guildId,
    (body: PermissionsUpdate) => api<PermissionsResponse>('PUT', `${g(guildId)}/permissions`, { body }),
    'Permissions enregistrées.',
    [['permissions'], ['config']],
  )

export const useInvalidateMe = () => {
  const client = useQueryClient()
  return () => client.invalidateQueries({ queryKey: meQuery.queryKey })
}

export type { Query } from './client'
