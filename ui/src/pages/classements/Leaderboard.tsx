// Classement d'une catégorie : rang (partagé par les ex æquo), membre, valeur ; la ligne de la personne
// connectée est mise en avant.

import { Trophy } from 'lucide-react'

import type { StatsBoardView } from '@/api/types'
import { cn } from '@/lib/utils'
import { EmptyState } from '@/molecules/EmptyState'
import { MemberName } from '@/molecules/MemberName'

export type LeaderboardProps = {
  board: StatsBoardView
  userId: string
  sheets: string | undefined
}

export const Leaderboard = ({ board, userId, sheets }: LeaderboardProps) => {
  if (board.lines.length === 0) {
    return (
      <EmptyState title="Personne n’est classé" icon={<Trophy aria-hidden />}>
        Rien à classer sur cette période.
      </EmptyState>
    )
  }
  return (
    <ol className="divide-y rounded-xl border bg-card shadow-xs" aria-label={board.label}>
      {board.lines.map((line) => {
        const mine = line.member.id === userId
        return (
          <li
            key={line.member.id}
            className={cn('flex items-center gap-3 px-4 py-2', mine && 'bg-brand-soft')}
            aria-current={mine ? 'true' : undefined}
          >
            <span className="w-8 shrink-0 text-right font-semibold text-ink-muted tabular-nums">{line.rank}</span>
            <MemberName member={line.member} guildId={sheets} className="min-w-0 flex-1" />
            <span className="shrink-0 font-medium text-ink tabular-nums">{line.display}</span>
          </li>
        )
      })}
    </ol>
  )
}
