// Fiche d'un bon plan : texte, lien, auteur, votes, et les gestes permis (voter, relire, retirer).

import { Check, ExternalLink, ThumbsUp, Trash2 } from 'lucide-react'

import { useReviewBonPlan, useVoteBonPlan, useWithdrawBonPlan } from '@/api/queries-bonsplans'
import type { BonPlanCategoryInfo, BonPlanView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import type { BadgeVariant } from '@/atoms/Badge'
import { Button } from '@/atoms/Button'
import { formatRelative } from '@/lib/format'
import { ConfirmAction } from '@/molecules/ConfirmAction'
import { RefuseDialog } from '@/pages/bonsplans/RefuseDialog'

const STATUS: Record<Exclude<BonPlanView['status'], 'valide'>, { label: string; variant: BadgeVariant }> = {
  en_attente: { label: 'En attente', variant: 'warning' },
  refuse: { label: 'Refusé', variant: 'danger' },
  retire: { label: 'Retiré', variant: 'neutral' },
}

export type PlanCardProps = {
  guildId: string
  plan: BonPlanView
  category: BonPlanCategoryInfo | undefined
  now: number
}

export const PlanCard = ({ guildId, plan, category, now }: PlanCardProps) => {
  const vote = useVoteBonPlan(guildId)
  const review = useReviewBonPlan(guildId)
  const withdraw = useWithdrawBonPlan(guildId)
  const status = plan.status === 'valide' ? null : STATUS[plan.status]
  return (
    <li className="grid gap-2 rounded-xl border bg-card px-4 py-3 shadow-xs">
      <div className="flex flex-wrap items-center gap-2">
        <h3 className="min-w-0 font-semibold break-words text-ink">
          {category && <span aria-hidden>{category.emoji} </span>}
          {plan.title}
        </h3>
        {category && <Badge variant="secondary">{category.label}</Badge>}
        {status && <Badge variant={status.variant}>{status.label}</Badge>}
      </div>
      <p className="text-sm break-words whitespace-pre-line text-ink-muted">{plan.body}</p>
      {plan.link && (
        <a
          href={plan.link}
          target="_blank"
          rel="noopener noreferrer nofollow"
          className="inline-flex w-fit items-center gap-1 text-sm break-all text-brand underline-offset-2 hover:underline"
        >
          <ExternalLink aria-hidden className="size-3.5 shrink-0" /> {plan.link}
        </a>
      )}
      {plan.reviewNote && <p className="text-sm break-words text-ink-muted">Motif : {plan.reviewNote}</p>}
      <p className="text-xs text-ink-subtle">
        Proposé par {plan.author.name}, {formatRelative(plan.createdAt, now)}
        {plan.status === 'valide' && ` · ${plan.votes} 👍`}
      </p>
      {(plan.canVote || plan.canReview || plan.canWithdraw) && (
        <div className="flex flex-wrap gap-2">
          {plan.canVote && (
            <Button
              size="sm"
              variant={plan.voted ? 'secondary' : 'outline'}
              aria-pressed={plan.voted}
              disabled={vote.isPending}
              onClick={() => vote.mutate(plan.id)}
            >
              <ThumbsUp aria-hidden /> Utile · {plan.votes}
            </Button>
          )}
          {plan.canReview && (
            <>
              <Button
                size="sm"
                disabled={review.isPending}
                onClick={() => review.mutate({ planId: plan.id, body: { verdict: 'valider', reason: null } })}
              >
                <Check aria-hidden /> Valider
              </Button>
              <RefuseDialog guildId={guildId} plan={plan} />
            </>
          )}
          {plan.canWithdraw && (
            <ConfirmAction
              trigger={
                <Button size="sm" variant="ghost">
                  <Trash2 aria-hidden /> Retirer
                </Button>
              }
              title={`Retirer « ${plan.title} » ?`}
              description={
                plan.mine && plan.status === 'en_attente'
                  ? 'Votre proposition est supprimée.'
                  : 'Le bon plan quitte la liste du clan ; il reste visible de son auteur, marqué retiré.'
              }
              confirm="Oui, retirer"
              pending={withdraw.isPending}
              onConfirm={() => withdraw.mutate(plan.id)}
            />
          )}
        </div>
      )}
    </li>
  )
}
