// Requêtes des ops (suite de `queries.ts`) : tableau, réponses, clôture, absences, assiduité.

import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import { plural } from '@/lib/format'

import { api } from './client'
import { g, useGuildMutation } from './queries'
import type {
  AbsenceCreate,
  AbsenceCreated,
  AbsencesResponse,
  Attendance,
  OpClose,
  OpCreate,
  OpStatus,
  OpView,
  OpsBoard,
} from './types'

const id = encodeURIComponent

export const opsQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'ops', 'board'],
    queryFn: ({ signal }) => api<OpsBoard>('GET', `${g(guildId)}/ops`, { signal }),
    // Les phases d'un conflit avancent toutes seules : relecture chaque minute.
    refetchInterval: 60_000,
  })

export const myAbsencesQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'ops', 'absences'],
    queryFn: ({ signal }) => api<AbsencesResponse>('GET', `${g(guildId)}/absences`, { signal }),
  })

export const attendanceQuery = (guildId: string, days: number) =>
  queryOptions({
    queryKey: ['guild', guildId, 'ops', 'assiduite', days],
    queryFn: ({ signal }) => api<Attendance>('GET', `${g(guildId)}/ops/assiduite`, { query: { jours: days }, signal }),
    placeholderData: keepPreviousData,
  })

/** Téléchargement du calendrier des ops (cookie de session, hors client JSON). */
export const opsCalendarHref = (guildId: string) => `/api${g(guildId)}/ops.ics`

const STATUS_DONE: Record<OpStatus, string> = {
  present: 'Présent noté.',
  retard: 'Retard noté.',
  absent: 'Absence notée.',
}

export const useCreateOp = (guildId: string) =>
  useGuildMutation(
    guildId,
    (body: OpCreate) => api<OpView>('POST', `${g(guildId)}/ops`, { body }),
    (op) => `Op créée : ${op.label}.`,
    [['ops']],
  )

export const useAnswerOp = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ opId, status }: { opId: string; status: OpStatus }) =>
      api<OpView>('PUT', `${g(guildId)}/ops/${id(opId)}/reponse`, { body: { status } }),
    (_op, { status }) => STATUS_DONE[status],
    [['ops', 'board']],
  )

export const useCloseOp = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ opId, body }: { opId: string; body: OpClose }) =>
      api<OpView>('POST', `${g(guildId)}/ops/${id(opId)}/cloture`, { body }),
    (op) => (op.outcome === 'annulee' ? `Op annulée : ${op.label}.` : `Op close : ${op.label}.`),
    [['ops']],
  )

export const useCreateAbsence = (guildId: string) =>
  useGuildMutation(
    guildId,
    (body: AbsenceCreate) => api<AbsenceCreated>('POST', `${g(guildId)}/absences`, { body }),
    ({ applied }) =>
      applied > 0
        ? `Absence notée : ${plural(applied, 'op déjà prévue', 'ops déjà prévues')} vous comptent absent.`
        : 'Absence notée.',
    [['ops']],
  )

export const useDeleteAbsence = (guildId: string) =>
  useGuildMutation(
    guildId,
    (absenceId: string) => api<void>('DELETE', `${g(guildId)}/absences/${id(absenceId)}`),
    'Absence retirée : les ops de la période attendent à nouveau votre réponse.',
    [['ops']],
  )
