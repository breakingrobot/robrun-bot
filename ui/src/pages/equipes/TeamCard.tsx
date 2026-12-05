import { UserPlus } from 'lucide-react'

import type { TeamView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { Button } from '@/atoms/Button'
import { useGuild } from '@/lib/guild-context'
import { TeamDot } from '@/molecules/TeamDot'
import { useBoard } from '@/pages/equipes/board-context'
import { DropZone } from '@/pages/equipes/DropZone'
import { MemberChip } from '@/pages/equipes/MemberChip'
import { MemberMenu } from '@/pages/equipes/MemberMenu'
import { TeamMenu } from '@/pages/equipes/TeamMenu'

const TRIO = 3

export type TeamCardProps = { team: TeamView }

/** Équipe : trio (3 places), remplaçants, capitaine ; boutons pour la rejoindre. */
export const TeamCard = ({ team }: TeamCardProps) => {
  const { userId } = useGuild()
  const { board, canJoin, act, pending } = useBoard()
  const member = [...team.titulaires, ...team.remplacants].some((item) => item.member.id === userId)
  const free = Math.max(0, TRIO - team.titulaires.length)
  const canTakeSeat = canJoin && !member && !board.me.titulaireOf
  return (
    <article className="flex flex-col rounded-xl border bg-card px-4 py-3 shadow-xs" aria-label={`Équipe ${team.name}`}>
      <header className="flex items-center gap-2">
        <TeamDot color={team.color} className="size-3" />
        <h3 className="min-w-0 truncate font-semibold text-ink">{team.name}</h3>
        <div className="ml-auto flex items-center gap-1">
          {team.trioInGame ? (
            <Badge variant="success">Trio en jeu</Badge>
          ) : (
            team.full && <Badge variant="neutral">Complet</Badge>
          )}
          {team.canManage && <TeamMenu team={team} />}
        </div>
      </header>
      <p className="text-xs text-ink-subtle">Capitaine : {team.captain.name}</p>

      <DropZone
        spot={{ kind: 'team', teamId: team.id, role: 'titulaire' }}
        label={`Trio de ${team.name}`}
        className="-m-1 mt-3 p-1"
      >
        <h4 className="mb-1.5 text-xs font-medium tracking-wide text-ink-subtle uppercase">
          Trio · {team.titulaires.length}/{TRIO}
        </h4>
        <ul className="grid gap-1.5">
          {team.titulaires.map((item) => {
            const spot = { kind: 'team', teamId: team.id, role: 'titulaire' } as const
            return (
              <MemberChip
                key={item.member.id}
                item={item}
                spot={spot}
                captain={item.member.id === team.captain.id}
                menu={<MemberMenu item={item} spot={spot} team={team} />}
              />
            )
          })}
          {Array.from({ length: free }, (_, index) => (
            <li
              key={`libre-${index}`}
              className="flex min-h-10 items-center justify-between gap-2 rounded-lg border border-dashed px-2 py-1 text-sm text-ink-subtle"
            >
              Place libre
              {index === 0 && canTakeSeat && (
                <Button
                  size="sm"
                  variant="ghost"
                  disabled={pending}
                  onClick={() => act({ kind: 'join', teamId: team.id, body: { role: 'titulaire' } })}
                >
                  <UserPlus aria-hidden /> Prendre la place
                </Button>
              )}
            </li>
          ))}
        </ul>
      </DropZone>

      <DropZone
        spot={{ kind: 'team', teamId: team.id, role: 'remplacant' }}
        label={`Remplaçants de ${team.name}`}
        className="-m-1 mt-3 p-1"
      >
        <h4 className="mb-1.5 text-xs font-medium tracking-wide text-ink-subtle uppercase">
          Remplaçants · {team.remplacants.length}
        </h4>
        <ul className="grid gap-1.5">
          {team.remplacants.map((item) => {
            const spot = { kind: 'team', teamId: team.id, role: 'remplacant' } as const
            return (
              <MemberChip
                key={item.member.id}
                item={item}
                spot={spot}
                captain={item.member.id === team.captain.id}
                menu={<MemberMenu item={item} spot={spot} team={team} />}
              />
            )
          })}
          {team.remplacants.length === 0 && !board.canManageAll && (
            <li className="text-sm text-ink-subtle">Aucun remplaçant.</li>
          )}
          {board.canManageAll && team.remplacants.length === 0 && (
            <li className="rounded-lg border border-dashed px-2 py-2 text-center text-xs text-ink-subtle">
              Déposez un membre ici
            </li>
          )}
        </ul>
        {canJoin && !member && (
          <Button
            size="sm"
            variant="outline"
            className="mt-2 w-full"
            disabled={pending}
            onClick={() => act({ kind: 'join', teamId: team.id, body: { role: 'remplacant' } })}
          >
            Rejoindre comme remplaçant
          </Button>
        )}
      </DropZone>
    </article>
  )
}
