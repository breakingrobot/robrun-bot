import { Newspaper } from 'lucide-react'

import type { AnnoncesBoard } from '@/api/types'
import { EmptyState } from '@/molecules/EmptyState'
import { Section } from '@/molecules/Section'
import { AnnonceCard } from '@/pages/annonces/AnnonceCard'

export type AnnoncesViewProps = { guildId: string; board: AnnoncesBoard }

/** Historique des annonces, la plus récente dépliée. */
export const AnnoncesView = ({ guildId, board }: AnnoncesViewProps) => (
  <Section
    id="annonces"
    title="Historique"
    description="Les cinquante dernières annonces Steam, telles que publiées sur Discord."
  >
    {board.items.length === 0 ? (
      <EmptyState title="Aucune annonce pour l’instant" icon={<Newspaper aria-hidden />}>
        {board.channelConfigured
          ? 'Les annonces Steam apparaîtront ici dès leur publication (relevé toutes les 15 minutes).'
          : 'Aucun salon d’annonces n’est réglé : un admin le règle avec /config annonces sur Discord.'}
      </EmptyState>
    ) : (
      <div className="grid gap-4">
        {board.items.map((annonce, index) => (
          <AnnonceCard
            key={annonce.id}
            guildId={guildId}
            annonce={annonce}
            canManage={board.canManage}
            expanded={index === 0}
          />
        ))}
      </div>
    )}
  </Section>
)
