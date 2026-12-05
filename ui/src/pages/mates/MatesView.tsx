import { Gamepad2 } from 'lucide-react'

import type { MatesBoard } from '@/api/types'
import { useNow } from '@/hooks/use-now'
import { EmptyState } from '@/molecules/EmptyState'
import { Section } from '@/molecules/Section'
import { MatesHistory } from '@/pages/mates/MatesHistory'
import { SearchCard } from '@/pages/mates/SearchCard'
import { SubscriptionsSection } from '@/pages/mates/SubscriptionsSection'
import { SuggestionsSection } from '@/pages/mates/SuggestionsSection'

export type MatesViewProps = {
  guildId: string
  board: MatesBoard
  /** Membre du clan avec `mates.chercher` : lancer, rejoindre, s'abonner. */
  canAct: boolean
  /** Lien vers les fiches (`membre.fiche`). */
  sheets: string | undefined
}

export const MatesView = ({ guildId, board, canAct, sheets }: MatesViewProps) => {
  const now = useNow(30_000)
  return (
    <>
      <Section
        id="en-cours"
        title="Recherches en cours"
        description="Prenez une place : un vocal s’ouvre sur Discord quand le groupe est complet."
      >
        {board.active.length === 0 ? (
          <EmptyState title="Aucune recherche en cours" icon={<Gamepad2 aria-hidden />}>
            Personne avec qui jouer ? Lancez une recherche ici, depuis le panneau Discord ou avec /mates chercher.
          </EmptyState>
        ) : (
          <div className="grid gap-4 lg:grid-cols-2">
            {board.active.map((search) => (
              <SearchCard key={search.id} guildId={guildId} search={search} canAct={canAct} sheets={sheets} now={now} />
            ))}
          </div>
        )}
      </Section>
      <SuggestionsSection members={board.suggestions} sheets={sheets} />
      {canAct && (
        <SubscriptionsSection guildId={guildId} activities={board.activities} subscriptions={board.subscriptions} />
      )}
      <MatesHistory searches={board.history} />
    </>
  )
}
