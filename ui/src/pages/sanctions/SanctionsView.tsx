import { Link } from '@tanstack/react-router'
import { Gavel } from 'lucide-react'

import type { SanctionBoard } from '@/api/types'
import { EmptyState } from '@/molecules/EmptyState'
import { Section } from '@/molecules/Section'
import { MembersTally } from '@/pages/sanctions/MembersTally'
import { SanctionCard } from '@/pages/sanctions/SanctionCard'

export type SanctionsViewProps = {
  guildId: string
  board: SanctionBoard
  /** Membre dont on lit tout l'historique. */
  membre: string | undefined
  /** Lien vers les fiches (`membre.fiche`). */
  sheets: string | undefined
}

export const SanctionsView = ({ guildId, board, membre, sheets }: SanctionsViewProps) => {
  const name = board.members[0]?.member.name ?? board.sanctions[0]?.member.name
  return (
    <>
      {!membre && <MembersTally guildId={guildId} members={board.members} />}
      <Section
        id="historique"
        title={membre ? `Historique de ${name ?? 'ce membre'}` : 'Dernières sanctions'}
        description={membre ? 'Toutes ses sanctions, levées comprises.' : 'Les cinquante plus récentes du serveur.'}
        actions={
          membre ? (
            <Link
              to="/serveurs/$guildId/sanctions"
              params={{ guildId }}
              className="tap text-sm text-brand hover:underline"
            >
              Tout le serveur
            </Link>
          ) : undefined
        }
      >
        {board.sanctions.length === 0 ? (
          <EmptyState title="Aucune sanction" icon={<Gavel aria-hidden />}>
            {board.canManage
              ? 'Avertir ou noter : bouton « Nouvelle sanction », ou /sanction sur Discord.'
              : 'Rien n’est consigné ici pour l’instant.'}
          </EmptyState>
        ) : (
          <ul className="grid gap-2">
            {board.sanctions.map((sanction) => (
              <SanctionCard key={sanction.id} guildId={guildId} sanction={sanction} sheets={sheets} />
            ))}
          </ul>
        )}
      </Section>
    </>
  )
}
