// Requêtes des outils transverses du site (suite de `queries.ts`) : santé, exports CSV côté client.

import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import { api } from './client'
import type { JournalResponse, Page, TicketsResponse } from './types'
import type { GuildHealth } from './types-site'

const g = (guildId: string) => `/guilds/${encodeURIComponent(guildId)}`

export const healthQuery = (guildId: string, jours: string | undefined) =>
  queryOptions({
    queryKey: ['guild', guildId, 'health', jours ?? ''],
    queryFn: ({ signal }) => api<GuildHealth>('GET', `${g(guildId)}/health`, { query: { jours }, signal }),
    placeholderData: keepPreviousData,
  })

/** Toutes les pages d'une liste paginée, pour un export CSV (20 pages au plus). */
const allPages = async <T>(load: (page: number) => Promise<Page<T>>, maxPages = 20): Promise<T[]> => {
  const first = await load(1)
  const pages = Math.min(maxPages, Math.ceil(first.total / Math.max(1, first.pageSize)))
  const rest = await Promise.all(Array.from({ length: Math.max(0, pages - 1) }, (_, index) => load(index + 2)))
  return [first, ...rest].flatMap((page) => page.items)
}

export const fetchJournalForExport = (guildId: string, action: string | undefined) =>
  allPages(async (page) => {
    const response = await api<JournalResponse>('GET', `${g(guildId)}/journal`, { query: { action, page } })
    return response.list
  })

export const fetchTicketsForExport = (query: { q?: string; status?: string }) =>
  allPages((page) => api<TicketsResponse>('GET', '/tickets', { query: { ...query, page } }))
