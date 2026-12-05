import { CalendarClock } from 'lucide-react'

import type { Home, OpsBoard, RaidAlertView } from '@/api/types'
import { notInGame, pickOp } from '@/lib/guerre'
import { EmptyState } from '@/molecules/EmptyState'
import { InGamePanel } from '@/pages/guerre/InGamePanel'
import { OpHeadline } from '@/pages/guerre/OpHeadline'
import { OpSwitcher } from '@/pages/guerre/OpSwitcher'
import type { PanelState } from '@/pages/guerre/panel-state'
import { RaidPanel } from '@/pages/guerre/RaidPanel'
import { TrioBoard } from '@/pages/guerre/TrioBoard'

export type GuerreViewProps = {
  board: OpsBoard
  /** Alertes raid ouvertes ; `null` sans `raid.alerter` (encadré masqué). */
  raid: PanelState<RaidAlertView[]>
  /** Accueil en direct ; `null` sans `steam.voir` ou hors du clan (encadré masqué). */
  home: PanelState<Home>
  now: number
  /** Op demandée dans l'adresse. */
  wanted?: string | undefined
  onPick: (opId: string) => void
}

/** Écran de guerre : op suivie en tête, trios à gauche, alertes et joueurs en jeu à droite. */
export const GuerreView = ({ board, raid, home, now, wanted, onPick }: GuerreViewProps) => {
  const { op, wantedGone } = pickOp(board.upcoming, now, wanted)
  const side = raid !== null || home !== null
  return (
    <div className="flex flex-col gap-4 lg:h-full lg:min-h-0">
      {wantedGone && (
        <p role="status" className="text-lg text-internal">
          L’op demandée est close ou introuvable : l’écran suit la prochaine.
        </p>
      )}
      {op === null ? (
        <EmptyState title="Aucune op ouverte" icon={<CalendarClock aria-hidden />}>
          L’écran suivra la prochaine op dès qu’elle sera annoncée.
        </EmptyState>
      ) : (
        <>
          <OpHeadline op={op} now={now} />
          <OpSwitcher ops={board.upcoming} current={op.id} now={now} onPick={onPick} />
        </>
      )}
      <div
        className={
          side
            ? 'grid gap-4 lg:min-h-0 lg:flex-1 lg:grid-cols-[2fr_1fr] lg:grid-rows-[auto_1fr]'
            : 'grid gap-4 lg:min-h-0 lg:flex-1'
        }
      >
        {op !== null && <TrioBoard op={op} />}
        {raid !== null && <RaidPanel alerts={raid} now={now} />}
        {home !== null && (
          <InGamePanel
            players={typeof home === 'string' ? home : home.inGame}
            missing={
              op === null || typeof home === 'string' ? [] : notInGame(op, new Set(home.inGame.map((p) => p.member.id)))
            }
          />
        )}
      </div>
    </div>
  )
}
