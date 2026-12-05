// Contexte du tableau des équipes d'un cycle : données, droits et actions, partagés par ses cartes.

import { createContext, use } from 'react'

import type { BoardAction } from '@/api/queries-clan'
import type { Board, CycleSummary } from '@/api/types'
import type { Dragged, Spot } from '@/lib/board-move'

export type BoardContextValue = {
  guildId: string
  board: Board
  /** Autres cycles en cours (reconduction d'une équipe). */
  otherCycles: CycleSummary[]
  /** Peut s'inscrire : `equipe.rejoindre` et compte Steam lié. */
  canJoin: boolean
  pending: boolean
  /** `done` : après une réponse favorable du bot. */
  act: (action: BoardAction, done?: () => void) => void
  move: (dragged: Dragged, to: Spot) => void
}

export const BoardContext = createContext<BoardContextValue | null>(null)

export const useBoard = (): BoardContextValue => {
  const value = use(BoardContext)
  if (!value) throw new Error('useBoard hors du tableau des équipes')
  return value
}
