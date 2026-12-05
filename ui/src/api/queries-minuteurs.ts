// Requêtes des minuteurs (suite de `queries.ts`) : tableau, lancer, arrêter, relancer, améliorations, durées de
// référence.

import { queryOptions } from '@tanstack/react-query'

import { api } from './client'
import { g, useGuildMutation } from './queries'
import type { TimerBoard, TimerCreate, TimerSettingView, TimerUpgrades, TimerView } from './types'

const id = encodeURIComponent

export const timersQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'minuteurs', 'board'],
    queryFn: ({ signal }) => api<TimerBoard>('GET', `${g(guildId)}/minuteurs`, { signal }),
    // Les échéances tombent sans action sur le site : relecture régulière.
    refetchInterval: 30_000,
  })

export const useStartTimer = (guildId: string) =>
  useGuildMutation(
    guildId,
    (body: TimerCreate) => api<TimerView>('POST', `${g(guildId)}/minuteurs`, { body }),
    (timer) => `Minuteur « ${timer.name} » lancé : message privé à l’échéance.`,
    [['minuteurs']],
  )

export const useStopTimer = (guildId: string) =>
  useGuildMutation(
    guildId,
    (timer: TimerView) => api<null>('DELETE', `${g(guildId)}/minuteurs/${id(timer.id)}`),
    (_, timer) => `Minuteur « ${timer.name} » arrêté.`,
    [['minuteurs']],
  )

export const useRelaunchTimer = (guildId: string) =>
  useGuildMutation(
    guildId,
    (timerId: string) => api<TimerView>('POST', `${g(guildId)}/minuteurs/${id(timerId)}/relance`, { body: {} }),
    (timer) => `Minuteur « ${timer.name} » relancé.`,
    [['minuteurs']],
  )

export const useSaveTimerUpgrades = (guildId: string) =>
  useGuildMutation(
    guildId,
    (body: TimerUpgrades) => api<TimerUpgrades>('PUT', `${g(guildId)}/minuteurs/ameliorations`, { body }),
    'Améliorations enregistrées.',
    [['minuteurs']],
  )

export const useSaveTimerSetting = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ key, value }: { key: string; value: number }) =>
      api<TimerSettingView>('PUT', `${g(guildId)}/minuteurs/reglages/${id(key)}`, { body: { value } }),
    (setting) => `${setting.label} : réglage enregistré.`,
    [['minuteurs']],
  )
