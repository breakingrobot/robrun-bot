import { Link } from '@tanstack/react-router'

import type { TeamInGame } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { useGuild } from '@/lib/guild-context'
import { EmptyState } from '@/molecules/EmptyState'
import { MemberAvatar } from '@/molecules/MemberAvatar'
import { TeamDot } from '@/molecules/TeamDot'

export type TeamsInGameProps = { teams: TeamInGame[] }

/** Équipes dont au moins un membre est en jeu, trios complets d'abord. */
export const TeamsInGame = ({ teams }: TeamsInGameProps) => {
  const { guild } = useGuild()
  if (teams.length === 0) return <EmptyState title="Aucune équipe en jeu" />
  return (
    <ul className="grid gap-2 sm:grid-cols-2 xl:grid-cols-3">
      {teams.map((item) => (
        <li key={item.team.id} className="rounded-xl border bg-card px-4 py-3 shadow-xs">
          <div className="flex items-center gap-2">
            <TeamDot color={item.team.color} />
            <Link
              to="/serveurs/$guildId/equipes"
              params={{ guildId: guild.id }}
              search={{ cycle: item.cycleId }}
              className="tap min-w-0 truncate rounded-sm font-medium text-ink hover:text-brand"
            >
              {item.team.name}
            </Link>
            {item.trioInGame && (
              <Badge variant="success" className="ml-auto">
                Trio en jeu
              </Badge>
            )}
          </div>
          <ul className="mt-2 flex flex-wrap gap-1.5" aria-label={`Membres de ${item.team.name} en jeu`}>
            {item.players.map((player) => (
              <li
                key={player.id}
                className="flex items-center gap-1.5 rounded-full bg-surface-sunken py-0.5 pr-2.5 pl-0.5 text-sm"
              >
                <MemberAvatar member={player} className="size-5" />
                {player.name}
              </li>
            ))}
          </ul>
        </li>
      ))}
    </ul>
  )
}
