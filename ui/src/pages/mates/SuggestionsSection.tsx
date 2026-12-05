import { UserRoundSearch } from 'lucide-react'

import type { MemberRef } from '@/api/types'
import { EmptyState } from '@/molecules/EmptyState'
import { MemberName } from '@/molecules/MemberName'
import { Section } from '@/molecules/Section'

export type SuggestionsSectionProps = {
  members: MemberRef[]
  /** Lien vers les fiches (`membre.fiche`). */
  sheets: string | undefined
}

/** Joueurs en jeu sans équipe connectée, d'après « Qui est en jeu » : de quoi compléter un groupe. */
export const SuggestionsSection = ({ members, sheets }: SuggestionsSectionProps) => (
  <Section
    id="seuls-en-jeu"
    title="En jeu sans équipe connectée"
    description="Membres vus en jeu dont aucun coéquipier ne joue : proposez-leur de vous rejoindre."
  >
    {members.length === 0 ? (
      <EmptyState title="Personne ne joue seul" icon={<UserRoundSearch aria-hidden />}>
        Les membres en jeu sans leur équipe apparaissent ici (comptes Steam liés et visibles).
      </EmptyState>
    ) : (
      <ul className="flex flex-wrap gap-x-5 gap-y-2 rounded-xl border bg-card px-4 py-3 text-sm shadow-xs">
        {members.map((member) => (
          <li key={member.id}>
            <MemberName member={member} guildId={sheets} />
          </li>
        ))}
      </ul>
    )}
  </Section>
)
