import { Crown } from 'lucide-react'

import type { TeamView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { MemberName } from '@/molecules/MemberName'
import { TeamDot } from '@/molecules/TeamDot'

export type TeamSummaryProps = { team: TeamView; sheets: string | undefined }

/** Équipe d'un cycle, en lecture : trio, remplaçants, capitaine. */
export const TeamSummary = ({ team, sheets }: TeamSummaryProps) => (
  <article className="rounded-xl border bg-card px-4 py-3 shadow-xs">
    <header className="flex items-center gap-2">
      <TeamDot color={team.color} />
      <h3 className="min-w-0 truncate font-semibold text-ink">{team.name}</h3>
      {team.full && (
        <Badge variant="neutral" className="ml-auto">
          Trio complet
        </Badge>
      )}
    </header>
    <ul className="mt-2 grid gap-1 text-sm" aria-label={`Membres de ${team.name}`}>
      {[...team.titulaires, ...team.remplacants].map((item) => (
        <li key={item.member.id} className="flex items-center gap-2">
          <MemberName member={item.member} guildId={sheets} />
          {item.member.id === team.captain.id && (
            <Crown className="size-3.5 shrink-0 text-internal" aria-label="Capitaine" />
          )}
          {team.remplacants.includes(item) && <span className="text-xs text-ink-subtle">remplaçant</span>}
        </li>
      ))}
    </ul>
  </article>
)
