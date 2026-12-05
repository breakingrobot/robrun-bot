import { useState } from 'react'
import type { ReactNode } from 'react'

import type { Spot } from '@/lib/board-move'
import { cn } from '@/lib/utils'
import { useBoard } from '@/pages/equipes/board-context'
import { dragData, fullTeam } from '@/pages/equipes/use-board-move'

export type DropZoneProps = { spot: Spot; label: string; children: ReactNode; className?: string }

/** Zone où le staff dépose un membre glissé (trio, remplaçants, réserve). Inerte pour les autres. */
export const DropZone = ({ spot, label, children, className }: DropZoneProps) => {
  const { board, move } = useBoard()
  const [over, setOver] = useState(false)
  if (!board.canManageAll) return <div className={className}>{children}</div>
  return (
    // Zone de dépôt du glisser-déposer ; au clavier et au doigt, le menu « Déplacer vers… » d'un membre.
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- souris seulement, alternative au menu
    <div
      role="group"
      aria-label={label}
      className={cn('rounded-lg transition-colors', over && 'bg-brand-soft ring-2 ring-brand/40', className)}
      onDragOver={(event) => {
        // Le contenu glissé n'est lisible qu'au dépôt : seul un trio complet est refusé dès le survol.
        if (
          !dragData.accepts(event.dataTransfer) ||
          (spot.kind === 'team' && spot.role === 'titulaire' && fullTeam(board, spot.teamId))
        ) {
          return
        }
        event.preventDefault()
        event.dataTransfer.dropEffect = 'move'
        setOver(true)
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(event) => {
        event.preventDefault()
        setOver(false)
        const dragged = dragData.get(event.dataTransfer)
        if (dragged) move(dragged, spot)
      }}
    >
      {children}
    </div>
  )
}
