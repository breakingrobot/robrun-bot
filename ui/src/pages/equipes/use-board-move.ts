// Déplacements du staff sur le tableau (glisser-déposer ou menu « Déplacer vers… ») : les requêtes
// partent l'une après l'autre ; le dernier tableau renvoyé remplace le cache.

import { useMutation, useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'

import { errorMessage } from '@/api/client'
import { boardQuery, boardRequest, refreshAround } from '@/api/queries-clan'
import type { BoardAction } from '@/api/queries-clan'
import type { Board } from '@/api/types'
import { moveActions, moveRefusal } from '@/lib/board-move'
import type { Dragged, Spot } from '@/lib/board-move'

/** L'une après l'autre : l'ordre compte (libérer une place avant d'en prendre une autre). */
const runInOrder = async (
  guildId: string,
  cycleId: string,
  actions: BoardAction[],
  last: Board | null = null,
): Promise<Board | null> => {
  const [first, ...rest] = actions
  if (!first) return last
  const board = await boardRequest(guildId, cycleId, first)
  return runInOrder(guildId, cycleId, rest, board)
}

export const useBoardMove = (guildId: string, cycleId: string) => {
  const client = useQueryClient()
  return useMutation({
    mutationFn: async ({ dragged, to }: { dragged: Dragged; to: Spot }) => {
      const board = client.getQueryData(boardQuery(guildId, cycleId).queryKey)
      const refusal = moveRefusal(dragged, to, (teamId) => fullTeam(board, teamId))
      if (refusal) throw new Error(refusal)
      return await runInOrder(guildId, cycleId, moveActions(dragged, to))
    },
    onSuccess: async (board) => {
      if (!board) return
      client.setQueryData(boardQuery(guildId, cycleId).queryKey, board)
      toast.success('Membre déplacé.')
      await refreshAround(client, guildId)
    },
    onError: async (error) => {
      toast.error(errorMessage(error))
      // Une partie du déplacement a pu passer : le tableau est relu.
      await client.invalidateQueries({ queryKey: boardQuery(guildId, cycleId).queryKey })
    },
  })
}

/** Trio complet d'après le tableau en cache. */
export const fullTeam = (board: Board | undefined, teamId: string) =>
  board?.teams.some((team) => team.id === teamId && team.full) ?? false

const DRAG_TYPE = 'application/x-equipe-membre'

const isSpot = (value: unknown): value is Spot =>
  typeof value === 'object' &&
  value !== null &&
  'kind' in value &&
  (value.kind === 'reserve' ||
    (value.kind === 'team' &&
      'teamId' in value &&
      typeof value.teamId === 'string' &&
      'role' in value &&
      (value.role === 'titulaire' || value.role === 'remplacant')))

const isDragged = (value: unknown): value is Dragged =>
  typeof value === 'object' &&
  value !== null &&
  'userId' in value &&
  typeof value.userId === 'string' &&
  'from' in value &&
  isSpot(value.from)

/** Données glissées, posées dans `dataTransfer`. */
export const dragData = {
  set: (transfer: DataTransfer, dragged: Dragged) => {
    transfer.setData(DRAG_TYPE, JSON.stringify(dragged))
    transfer.effectAllowed = 'move'
  },
  get: (transfer: DataTransfer): Dragged | null => {
    try {
      const value: unknown = JSON.parse(transfer.getData(DRAG_TYPE))
      return isDragged(value) ? value : null
    } catch {
      return null
    }
  },
  accepts: (transfer: DataTransfer) => transfer.types.includes(DRAG_TYPE),
}
