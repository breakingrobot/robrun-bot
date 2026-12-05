// Requêtes des cibles de raid (suite de `queries.ts`) : galerie, captures, fiche, statut, intérêt, conversion en
// op, export.

import { queryOptions } from '@tanstack/react-query'

import { STATUS_LABELS } from '@/lib/cibles'

import { api } from './client'
import { g, useGuildMutation } from './queries'
import type { CibleInput, CibleOpInput, CiblesBoard, CibleStatus, CibleView } from './types'

const id = encodeURIComponent

export const ciblesQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'cibles', 'board'],
    queryFn: ({ signal }) => api<CiblesBoard>('GET', `${g(guildId)}/cibles`, { signal }),
  })

/** Adresse d'une capture (image servie au clan par l'API). */
export const captureSrc = (guildId: string, cibleId: string, position: number) =>
  `/api${g(guildId)}/cibles/${id(cibleId)}/captures/${position}`

/** Export CSV (`cible.gerer`), journalisé par le bot. */
export const ciblesExportHref = (guildId: string) => `/api${g(guildId)}/cibles.csv`

export const useUpdateCible = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ cibleId, body }: { cibleId: string; body: CibleInput }) =>
      api<CibleView>('PUT', `${g(guildId)}/cibles/${id(cibleId)}`, { body }),
    (cible) => `Fiche de ${cible.name} enregistrée.`,
    // Un district nouveau rejoint le référentiel.
    [['cibles'], ['raid', 'districts']],
  )

export const useSetCibleStatus = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ cibleId, status }: { cibleId: string; status: CibleStatus }) =>
      api<CibleView>('PUT', `${g(guildId)}/cibles/${id(cibleId)}/statut`, { body: { status } }),
    (cible) => `${cible.name} : ${STATUS_LABELS[cible.status].toLowerCase()}.`,
    [['cibles']],
  )

export const useSetCibleInterest = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ cibleId, interested }: { cibleId: string; interested: boolean }) =>
      api<CibleView>('PUT', `${g(guildId)}/cibles/${id(cibleId)}/interet`, { body: { interested } }),
    (cible) => (cible.mine ? `Intérêt noté pour ${cible.name}.` : `Intérêt retiré pour ${cible.name}.`),
    [['cibles']],
  )

export const useConvertCible = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ cibleId, body }: { cibleId: string; body: CibleOpInput }) =>
      api<CibleView>('POST', `${g(guildId)}/cibles/${id(cibleId)}/op`, { body }),
    (cible) => `Op de raid créée sur ${cible.name}.`,
    [['cibles'], ['ops']],
  )
