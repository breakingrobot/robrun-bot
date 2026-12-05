// Requêtes des bons plans (suite de `queries.ts`) : page, proposition, relecture, vote, retrait.

import { queryOptions } from '@tanstack/react-query'

import { api } from './client'
import { g, useGuildMutation } from './queries'
import type { BonPlanBoard, BonPlanCreate, BonPlanDecision, BonPlanView } from './types'

const id = encodeURIComponent

export const bonsPlansQuery = (guildId: string) =>
  queryOptions({
    queryKey: ['guild', guildId, 'bonsplans', 'board'],
    queryFn: ({ signal }) => api<BonPlanBoard>('GET', `${g(guildId)}/bons-plans`, { signal }),
  })

export const useProposeBonPlan = (guildId: string) =>
  useGuildMutation(
    guildId,
    (body: BonPlanCreate) => api<BonPlanView>('POST', `${g(guildId)}/bons-plans`, { body }),
    (plan) => `« ${plan.title} » attend la relecture du staff.`,
    [['bonsplans']],
  )

export const useReviewBonPlan = (guildId: string) =>
  useGuildMutation(
    guildId,
    ({ planId, body }: { planId: string; body: BonPlanDecision }) =>
      api<BonPlanView>('POST', `${g(guildId)}/bons-plans/${id(planId)}/decision`, { body }),
    (plan) => (plan.status === 'valide' ? `« ${plan.title} » est validé.` : `« ${plan.title} » est refusé.`),
    [['bonsplans']],
  )

export const useVoteBonPlan = (guildId: string) =>
  useGuildMutation(
    guildId,
    (planId: string) => api<BonPlanView>('PUT', `${g(guildId)}/bons-plans/${id(planId)}/vote`, { body: {} }),
    (plan) => (plan.voted ? 'Vote compté.' : 'Vote retiré.'),
    [['bonsplans']],
  )

export const useWithdrawBonPlan = (guildId: string) =>
  useGuildMutation(
    guildId,
    (planId: string) => api<void>('DELETE', `${g(guildId)}/bons-plans/${id(planId)}`),
    'Bon plan retiré.',
    [['bonsplans']],
  )
