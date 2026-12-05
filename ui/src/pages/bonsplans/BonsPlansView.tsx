// Page des bons plans : file de relecture (staff), liste classée avec filtre et recherche, propositions de la
// personne connectée.

import { Lightbulb, Search } from 'lucide-react'
import { useState } from 'react'

import type { BonPlanBoard, BonPlanCategory } from '@/api/types'
import { Input } from '@/atoms/Input'
import { ToggleGroup, ToggleGroupItem } from '@/atoms/ToggleGroup'
import { useNow } from '@/hooks/use-now'
import { filterPlans } from '@/lib/bonsplans'
import { EmptyState } from '@/molecules/EmptyState'
import { Section } from '@/molecules/Section'
import { PlanCard } from '@/pages/bonsplans/PlanCard'

export type BonsPlansViewProps = {
  guildId: string
  board: BonPlanBoard
}

const ALL = 'toutes'

export const BonsPlansView = ({ guildId, board }: BonsPlansViewProps) => {
  const now = useNow(60_000)
  const [category, setCategory] = useState<BonPlanCategory | null>(null)
  const [search, setSearch] = useState('')
  const info = new Map(board.categories.map((item) => [item.code, item]))
  const shown = filterPlans(board.plans, category, search)
  const card = (plan: BonPlanBoard['plans'][number]) => (
    <PlanCard key={plan.id} guildId={guildId} plan={plan} category={info.get(plan.category)} now={now} />
  )
  return (
    <>
      {board.canManage && board.pending.length > 0 && (
        <Section
          id="a-relire"
          title={`À relire (${board.pending.length})`}
          description="Validez ce qui aide le clan, refusez le reste avec un motif. Personne ne relit ses propres propositions."
        >
          <ul className="grid gap-3">{board.pending.map((plan) => card(plan))}</ul>
        </Section>
      )}
      <Section
        id="bons-plans"
        title="Bons plans"
        description="Les astuces validées, les plus utiles d’abord. Votez 👍 pour celles qui vous ont servi."
        actions={
          <ToggleGroup
            type="single"
            className="flex flex-wrap"
            aria-label="Catégorie"
            value={category ?? ALL}
            onValueChange={(value) => {
              if (value) setCategory(value === ALL ? null : (value as BonPlanCategory))
            }}
          >
            <ToggleGroupItem value={ALL}>Toutes</ToggleGroupItem>
            {board.categories.map((item) => (
              <ToggleGroupItem key={item.code} value={item.code}>
                <span aria-hidden>{item.emoji}</span> {item.label}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        }
      >
        <div className="relative mb-3 max-w-sm">
          <Search aria-hidden className="pointer-events-none absolute top-2.5 left-3 size-4 text-ink-subtle" />
          <Input
            aria-label="Rechercher un bon plan"
            placeholder="Rechercher"
            className="pl-9"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
          />
        </div>
        {shown.length === 0 ? (
          <EmptyState title="Aucun bon plan ici" icon={<Lightbulb aria-hidden />}>
            {board.plans.length === 0
              ? 'Proposez le premier, ici ou avec /bonplan proposer sur Discord.'
              : 'Changez de catégorie ou de recherche.'}
          </EmptyState>
        ) : (
          <ul className="grid gap-3 lg:grid-cols-2">{shown.map((plan) => card(plan))}</ul>
        )}
      </Section>
      {board.mine.length > 0 && (
        <Section
          id="mes-propositions"
          title="Mes propositions"
          description="Où en sont les bons plans que vous avez proposés."
        >
          <ul className="grid gap-3 lg:grid-cols-2">{board.mine.map((plan) => card(plan))}</ul>
        </Section>
      )}
    </>
  )
}
