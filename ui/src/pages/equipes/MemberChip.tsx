// Membre sur le tableau : avatar, nom, créneau, en jeu ; glissable pour le staff ; menu d'actions.

import { Crown, GripVertical } from 'lucide-react'
import type { ReactNode } from 'react'

import type { TeamMemberView } from '@/api/types'
import type { Spot } from '@/lib/board-move'
import { cn } from '@/lib/utils'
import { MemberAvatar } from '@/molecules/MemberAvatar'
import { useBoard } from '@/pages/equipes/board-context'
import { dragData } from '@/pages/equipes/use-board-move'

export type MemberChipProps = {
  item: TeamMemberView
  spot: Spot
  captain?: boolean
  menu?: ReactNode
}

export const MemberChip = ({ item, spot, captain = false, menu }: MemberChipProps) => {
  const { board } = useBoard()
  const draggable = board.canManageAll
  return (
    // Glissable par le staff ; au clavier et au doigt, le menu « Déplacer vers… » fait de même.
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- souris seulement, alternative au menu
    <li
      draggable={draggable}
      onDragStart={(event) => dragData.set(event.dataTransfer, { userId: item.member.id, from: spot })}
      className={cn(
        'flex min-h-10 items-center gap-2 rounded-lg border bg-card px-2 py-1 text-sm',
        draggable && 'cursor-grab active:cursor-grabbing',
      )}
    >
      {draggable && <GripVertical className="size-3.5 shrink-0 text-ink-subtle" aria-hidden />}
      <span className="relative shrink-0">
        <MemberAvatar member={item.member} className="size-6" />
        {item.inGame && (
          <span
            className="absolute -right-0.5 -bottom-0.5 size-2.5 rounded-full bg-staff ring-2 ring-card"
            title="En jeu"
            aria-label="En jeu"
          />
        )}
      </span>
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-1 font-medium text-ink">
          <span className="truncate">{item.member.name}</span>
          {captain && <Crown className="size-3.5 shrink-0 text-internal" aria-label="Capitaine" />}
        </span>
        {item.slot && <span className="block truncate text-xs text-ink-subtle">{item.slot}</span>}
      </span>
      {menu}
    </li>
  )
}
