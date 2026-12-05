import { useQuery } from '@tanstack/react-query'
import { Puzzle } from 'lucide-react'

import { boardQuery, useBoardAction } from '@/api/queries-clan'
import type { BoardAction } from '@/api/queries-clan'
import type { CycleSummary } from '@/api/types'
import { Button } from '@/atoms/Button'
import type { Dragged, Spot } from '@/lib/board-move'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { ConfirmAction } from '@/molecules/ConfirmAction'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { Section } from '@/molecules/Section'
import { BoardContext } from '@/pages/equipes/board-context'
import { MyStatus } from '@/pages/equipes/MyStatus'
import { ReserveCard } from '@/pages/equipes/ReserveCard'
import { TeamCard } from '@/pages/equipes/TeamCard'
import { TeamDialog } from '@/pages/equipes/TeamDialog'
import { useBoardMove } from '@/pages/equipes/use-board-move'

export type BoardPanelProps = { cycleId: string; otherCycles: CycleSummary[] }

export const BoardPanel = ({ cycleId, otherCycles }: BoardPanelProps) => {
  const { guild } = useGuild()
  const query = useQuery(boardQuery(guild.id, cycleId))
  const action = useBoardAction(guild.id, cycleId)
  const move = useBoardMove(guild.id, cycleId)
  if (query.isPending) return <PageSkeleton stats={0} rows={6} />
  if (query.isError) return <QueryError error={query.error} retry={() => void query.refetch()} />
  const board = query.data
  const canJoin = hasPerm(guild, 'equipe.rejoindre') && board.me.linked
  const context = {
    guildId: guild.id,
    board,
    otherCycles,
    canJoin,
    pending: action.isPending || move.isPending,
    act: (next: BoardAction, done?: () => void) => action.mutate(next, done ? { onSuccess: done } : undefined),
    move: (dragged: Dragged, to: Spot) => move.mutate({ dragged, to }),
  }
  const open = board.teams.filter((team) => !team.full).length
  return (
    <BoardContext value={context}>
      <div className="grid gap-8">
        <MyStatus />
        <Section
          title="Équipes"
          description={
            board.canManageAll
              ? 'Glissez un membre d’une place à l’autre, ou passez par son menu.'
              : 'Trois titulaires par équipe, autant de remplaçants que voulu.'
          }
          actions={
            <>
              {board.canManageAll && board.reserve.length > 0 && open > 0 && (
                <ConfirmAction
                  trigger={
                    <Button size="sm" variant="outline">
                      <Puzzle aria-hidden /> Compléter avec la réserve
                    </Button>
                  }
                  title="Compléter les équipes ?"
                  description="Les membres de la réserve, du plus ancien au plus récent, prennent les places libres de titulaire."
                  confirm="Compléter"
                  pending={action.isPending}
                  onConfirm={() => action.mutate({ kind: 'autofill' })}
                />
              )}
              {canJoin && !board.me.titulaireOf && <TeamDialog mode="create" />}
            </>
          }
        >
          {board.teams.length === 0 ? (
            <p className="rounded-xl border border-dashed px-4 py-8 text-center text-sm text-ink-muted">
              Aucune équipe pour ce cycle. {canJoin ? 'Fondez la première !' : ''}
            </p>
          ) : (
            <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
              {board.teams.map((team) => (
                <TeamCard key={team.id} team={team} />
              ))}
            </div>
          )}
        </Section>
        <ReserveCard />
      </div>
    </BoardContext>
  )
}
