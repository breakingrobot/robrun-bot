import { Newspaper } from 'lucide-react'

import type { AnnoncesBoard } from '@/api/types'
import { EmptyState } from '@/molecules/EmptyState'
import { Section } from '@/molecules/Section'
import { AnnonceCard } from '@/pages/annonces/AnnonceCard'
import { PublishStaffForm } from '@/pages/annonces/PublishStaffForm'
import { StaffHistory } from '@/pages/annonces/StaffHistory'

export type AnnoncesViewProps = { guildId: string; board: AnnoncesBoard }

/** Annonce du staff (droit `annonces.publier`), annonces du staff publiées, historique Steam. */
export const AnnoncesView = ({ guildId, board }: AnnoncesViewProps) => (
  <>
    {board.canPublish && (
      <Section
        id="publier"
        title="Publier une annonce"
        description="Un message au nom du bot dans le salon choisi, comme /annonces publier sur Discord. Journalisé."
      >
        <PublishStaffForm guildId={guildId} channels={board.publishChannels} roles={board.mentionRoles} />
      </Section>
    )}
    {board.staffItems.length > 0 && (
      <Section id="staff" title="Annonces du staff" description="Les dernières annonces publiées par le staff.">
        <StaffHistory items={board.staffItems} />
      </Section>
    )}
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
  </>
)
