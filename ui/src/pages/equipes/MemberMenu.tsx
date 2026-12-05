// Menu d'un membre du tableau : changer de place, nommer capitaine, retirer ; pour le staff,
// « Déplacer vers… » (même effet que le glisser-déposer, au clavier et au doigt).

import { MoreHorizontal } from 'lucide-react'

import type { BoardAction } from '@/api/queries-clan'
import type { TeamMemberView, TeamView } from '@/api/types'
import { Button } from '@/atoms/Button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/atoms/DropdownMenu'
import { sameSpot } from '@/lib/board-move'
import type { Spot } from '@/lib/board-move'
import { useGuild } from '@/lib/guild-context'
import { useBoard } from '@/pages/equipes/board-context'

type Item = { key: string; label: string; run: () => void; danger?: boolean }

export type MemberMenuProps = { item: TeamMemberView; spot: Spot; team?: TeamView }

export const MemberMenu = ({ item, spot, team }: MemberMenuProps) => {
  const { userId } = useGuild()
  const { board, act, move, pending } = useBoard()
  const { id } = item.member
  const self = id === userId
  const target = self ? null : id
  const actions: Item[] = []
  const run = (action: BoardAction) => () => act(action)
  // Titulaire d'une autre équipe du cycle : le bot refuserait un second trio.
  const titulaireElsewhere = board.teams.some(
    (other) => other.id !== team?.id && other.titulaires.some((seat) => seat.member.id === id),
  )

  if (team && spot.kind === 'team') {
    if (self || team.canManage) {
      if (spot.role === 'titulaire') {
        actions.push({
          key: 'rempl',
          label: 'Passer remplaçant',
          run: run({ kind: 'join', teamId: team.id, body: { role: 'remplacant', userId: target } }),
        })
      } else if (!team.full && !titulaireElsewhere) {
        actions.push({
          key: 'titu',
          label: 'Passer titulaire',
          run: run({ kind: 'join', teamId: team.id, body: { role: 'titulaire', userId: target } }),
        })
      }
    }
    if (team.canManage && team.captain.id !== id) {
      actions.push({
        key: 'cap',
        label: 'Nommer capitaine',
        run: run({ kind: 'captain', teamId: team.id, userId: id }),
      })
    }
    if (self || team.canManage) {
      actions.push({
        key: 'leave',
        label: self ? 'Quitter l’équipe' : 'Retirer de l’équipe',
        danger: true,
        run: run({ kind: 'leave', teamId: team.id, userId: id }),
      })
    }
  } else if (self || board.canManageAll) {
    actions.push({
      key: 'reserve-leave',
      label: self ? 'Quitter la réserve' : 'Retirer de la réserve',
      danger: true,
      run: run({ kind: 'reserve-leave', userId: id }),
    })
  }

  // Déplacements du staff vers toutes les autres places du tableau.
  const moves: { key: string; label: string; to: Spot }[] = board.canManageAll
    ? [
        ...board.teams.flatMap((other) => [
          ...(other.full && !(spot.kind === 'team' && spot.teamId === other.id && spot.role === 'titulaire')
            ? []
            : [
                {
                  key: `${other.id}-t`,
                  label: `${other.name} · titulaire`,
                  to: { kind: 'team', teamId: other.id, role: 'titulaire' } as const,
                },
              ]),
          {
            key: `${other.id}-r`,
            label: `${other.name} · remplaçant`,
            to: { kind: 'team', teamId: other.id, role: 'remplacant' } as const,
          },
        ]),
        { key: 'reserve', label: 'Réserve', to: { kind: 'reserve' } as const },
      ].filter((option) => !sameSpot(option.to, spot))
    : []

  if (actions.length === 0 && moves.length === 0) return null
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button size="icon-sm" variant="ghost" aria-label={`Actions pour ${item.member.name}`} disabled={pending}>
          <MoreHorizontal aria-hidden />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="max-h-80 overflow-y-auto">
        {actions.map((action) => (
          <DropdownMenuItem
            key={action.key}
            onSelect={() => action.run()}
            className={action.danger ? 'text-danger' : undefined}
          >
            {action.label}
          </DropdownMenuItem>
        ))}
        {moves.length > 0 && (
          <>
            {actions.length > 0 && <DropdownMenuSeparator />}
            <DropdownMenuLabel>Déplacer vers…</DropdownMenuLabel>
            {moves.map((option) => (
              <DropdownMenuItem key={option.key} onSelect={() => move({ userId: id, from: spot }, option.to)}>
                {option.label}
              </DropdownMenuItem>
            ))}
          </>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
