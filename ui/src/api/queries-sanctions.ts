// Requêtes des sanctions (suite de `queries.ts`) : historique, avertissement ou note, levée.

import { queryOptions } from '@tanstack/react-query'

import { api } from './client'
import { g, useGuildMutation } from './queries'
import type { SanctionBoard, SanctionCreate, SanctionLift, SanctionView } from './types'

const id = encodeURIComponent

/** `membre` : tout l'historique d'un membre ; sinon les sanctions récentes du serveur. */
export const sanctionsQuery = (guildId: string, membre?: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'sanctions', membre ?? 'recentes'],
    queryFn: ({ signal }) =>
      api<SanctionBoard>('GET', `${g(guildId)}/sanctions${membre ? `?membre=${id(membre)}` : ''}`, { signal }),
  })

export const useCreateSanction = (guildId: string) =>
  useGuildMutation(
    guildId,
    (body: SanctionCreate) => api<SanctionView>('POST', `${g(guildId)}/sanctions`, { body }),
    (sanction) =>
      sanction.kind === 'note'
        ? `Note enregistrée pour ${sanction.member.name}.`
        : `Avertissement enregistré pour ${sanction.member.name}.`,
    [['sanctions'], ['journal']],
  )

export const useLiftSanction = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ sanctionId, body }: { sanctionId: string; body: SanctionLift }) =>
      api<SanctionView>('POST', `${g(guildId)}/sanctions/${id(sanctionId)}/levee`, { body }),
    (sanction) => `Sanction levée pour ${sanction.member.name}.`,
    [['sanctions'], ['journal']],
  )
