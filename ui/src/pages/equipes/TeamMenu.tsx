// Menu d'une équipe (capitaine ou staff) : modifier, reconduire dans un autre cycle ; supprimer (staff seulement).

import { Settings2 } from 'lucide-react'
import { useState } from 'react'

import { useRenewTeam } from '@/api/queries-clan'
import type { TeamView } from '@/api/types'
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@/atoms/AlertDialog'
import { Button } from '@/atoms/Button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/atoms/DropdownMenu'
import { cycleTitle } from '@/lib/clan'
import { useBoard } from '@/pages/equipes/board-context'
import { TeamDialog } from '@/pages/equipes/TeamDialog'

export type TeamMenuProps = { team: TeamView }

export const TeamMenu = ({ team }: TeamMenuProps) => {
  const { guildId, board, otherCycles, act, pending } = useBoard()
  const renew = useRenewTeam(guildId)
  const [editing, setEditing] = useState(false)
  const [deleting, setDeleting] = useState(false)
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button size="icon-sm" variant="ghost" aria-label={`Gérer l’équipe ${team.name}`} disabled={pending}>
            <Settings2 aria-hidden />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <DropdownMenuItem onSelect={() => setEditing(true)}>Modifier le nom et la couleur</DropdownMenuItem>
          {otherCycles.length > 0 && (
            <>
              <DropdownMenuSeparator />
              <DropdownMenuLabel>Reconduire dans…</DropdownMenuLabel>
              {otherCycles.map((cycle) => (
                <DropdownMenuItem key={cycle.id} onSelect={() => renew.mutate({ teamId: team.id, cycleId: cycle.id })}>
                  {cycleTitle(cycle)}
                </DropdownMenuItem>
              ))}
            </>
          )}
          {/* Comme sur Discord : supprimer une équipe est réservé à `equipe.gerer`, pas au capitaine. */}
          {board.canManageAll && (
            <>
              <DropdownMenuSeparator />
              <DropdownMenuItem className="text-danger" onSelect={() => setDeleting(true)}>
                Supprimer l’équipe
              </DropdownMenuItem>
            </>
          )}
        </DropdownMenuContent>
      </DropdownMenu>
      <TeamDialog mode="edit" team={team} open={editing} onOpenChange={setEditing} />
      <AlertDialog open={deleting} onOpenChange={setDeleting}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Supprimer l’équipe {team.name} ?</AlertDialogTitle>
            <AlertDialogDescription>
              Ses membres redeviennent libres de rejoindre une autre équipe ; son salon et son vocal sont retirés.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Annuler</AlertDialogCancel>
            <AlertDialogAction onClick={() => act({ kind: 'delete', teamId: team.id })}>Supprimer</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  )
}
