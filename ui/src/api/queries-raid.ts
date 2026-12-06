// Requêtes de l'alerte raid (suite de `queries.ts`) : tableau, base d'équipe, alerte, « J'arrive », clôture,
// rôle Défense.

import { queryOptions } from '@tanstack/react-query'

import { api } from './client'
import { g, useGuildMutation } from './queries'
import type {
  DistrictCorrection,
  DistrictInput,
  DistrictList,
  RaidAlertClose,
  RaidAlertView,
  RaidBaseInput,
  RaidBaseView,
  RaidBoard,
  RaidDefense,
} from './types'

const id = encodeURIComponent

export const raidQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'raid', 'board'],
    queryFn: ({ signal }) => api<RaidBoard>('GET', `${g(guildId)}/raid`, { signal }),
    // L'appel au rôle et la clôture d'office tombent sans action sur le site : relecture régulière.
    refetchInterval: 30_000,
  })

export const useSaveRaidBase = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ teamId, body }: { teamId: string; body: RaidBaseInput }) =>
      api<RaidBaseView>('PUT', `${g(guildId)}/raid/bases/${id(teamId)}`, { body }),
    (base) => `Base de ${base.teamName} enregistrée.`,
    [['raid']],
  )

export const useRaiseRaidAlert = (guildId: string) =>
  useGuildMutation(
    guildId,
    (baseId: string) => api<RaidAlertView>('POST', `${g(guildId)}/raid/alertes`, { body: { baseId } }),
    (alert) => `Alerte lancée sur la base de ${alert.teamName} : les défenseurs sont prévenus.`,
    [['raid']],
  )

export const useRespondRaidAlert = (guildId: string) =>
  useGuildMutation(
    guildId,
    (alertId: string) => api<RaidAlertView>('PUT', `${g(guildId)}/raid/alertes/${id(alertId)}/arrive`, { body: {} }),
    'Réponse notée : vous arrivez.',
    [['raid']],
  )

export const useCloseRaidAlert = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ alertId, body }: { alertId: string; body: RaidAlertClose }) =>
      api<RaidAlertView>('POST', `${g(guildId)}/raid/alertes/${id(alertId)}/cloture`, { body }),
    (alert) => `Alerte close : ${alert.teamName}.`,
    [['raid']],
  )

export const useSetRaidDefense = (guildId: string) =>
  useGuildMutation(
    guildId,
    (active: boolean) => api<RaidDefense>('PUT', `${g(guildId)}/raid/defense`, { body: { active } }),
    ({ active }) => (active ? 'Rôle Défense activé : vous serez prévenu des alertes.' : 'Rôle Défense coupé.'),
    [['raid']],
  )

/** Référentiel des districts : saisie d'une base ou d'une cible, corrections du staff. */
export const districtsQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'raid', 'districts'],
    queryFn: ({ signal }) => api<DistrictList>('GET', `${g(guildId)}/raid/districts`, { signal }),
  })

export const useCorrectDistrict = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ districtId, body }: { districtId: string; body: DistrictInput }) =>
      api<DistrictCorrection>('PUT', `${g(guildId)}/raid/districts/${id(districtId)}`, { body }),
    ({ district, merged, changed }) => {
      if (merged) return `Districts fusionnés dans ${district.label}.`
      return changed ? `District corrigé : ${district.label}.` : `Rien à changer : ${district.label} est déjà ainsi.`
    },
    [['raid'], ['cibles']],
  )

export const useRemoveDistrict = (guildId: string) =>
  useGuildMutation(
    guildId,
    (districtId: string) => api<void>('DELETE', `${g(guildId)}/raid/districts/${id(districtId)}`),
    'District retiré.',
    [['raid']],
  )
