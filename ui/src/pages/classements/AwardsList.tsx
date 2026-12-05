// Distinctions du cycle : les premiers de chaque catégorie, ex æquo compris.

import { Medal } from 'lucide-react'

import type { StatsAward } from '@/api/types'
import { EmptyState } from '@/molecules/EmptyState'
import { MemberName } from '@/molecules/MemberName'
import { CATEGORY_ICONS } from '@/pages/classements/category-icons'

export type AwardsListProps = {
  awards: StatsAward[]
  /** Lien vers les fiches (`membre.fiche`). */
  sheets: string | undefined
}

export const AwardsList = ({ awards, sheets }: AwardsListProps) => {
  if (awards.length === 0) {
    return (
      <EmptyState title="Aucune distinction" icon={<Medal aria-hidden />}>
        Personne n’est encore classé sur ce cycle.
      </EmptyState>
    )
  }
  return (
    <ul className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
      {awards.map((award) => {
        const Icon = CATEGORY_ICONS[award.category]
        return (
          <li key={award.category} className="rounded-xl border bg-card px-4 py-3 shadow-xs">
            <p className="flex items-center gap-2 font-semibold text-ink">
              <Icon className="size-4 text-brand" aria-hidden />
              {award.title}
              <span className="ml-auto text-sm font-normal text-ink-muted tabular-nums">{award.display}</span>
            </p>
            <div className="mt-2 flex flex-wrap gap-x-3 gap-y-1">
              {award.members.map((member) => (
                <MemberName key={member.id} member={member} guildId={sheets} />
              ))}
            </div>
          </li>
        )
      })}
    </ul>
  )
}
