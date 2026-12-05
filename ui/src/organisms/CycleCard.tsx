import { Link } from '@tanstack/react-router'
import { CalendarClock, ChevronRight } from 'lucide-react'
import type { ReactNode } from 'react'

import type { CycleSummary } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { cycleTitle, WIPE_SHORT, WIPE_SOURCES } from '@/lib/clan'
import { formatDateTime } from '@/lib/format'
import { Countdown } from '@/molecules/Countdown'

export type CycleCardProps = {
  guildId: string
  cycle: CycleSummary
  fetchedAt: number
  /** Objectif du jour en cours. */
  goal?: string | undefined
  /** Boutons du staff, sous la carte. */
  children?: ReactNode
}

/** Cycle en cours : serveur de jeu, jour, compte à rebours du wipe et lien vers son détail. */
export const CycleCard = ({ guildId, cycle, fetchedAt, goal, children }: CycleCardProps) => (
  <article className="flex flex-col rounded-xl border bg-card px-4 py-3.5 shadow-xs">
    <div className="flex items-start gap-3">
      <CalendarClock className="mt-0.5 size-5 shrink-0 text-brand" aria-hidden />
      <div className="min-w-0 flex-1">
        <Link
          to="/serveurs/$guildId/cycles/$cycleId"
          params={{ guildId, cycleId: cycle.id }}
          className="group tap flex items-center gap-1 rounded-sm font-semibold text-ink hover:text-brand"
        >
          <span className="truncate">{cycleTitle(cycle)}</span>
          <ChevronRight className="size-4 shrink-0 text-ink-subtle group-hover:text-brand" aria-hidden />
        </Link>
        <p className="text-sm text-ink-muted">{cycle.day === null ? 'Pas encore ouvert' : `Jour ${cycle.day} sur 7`}</p>
      </div>
      {cycle.day !== null && <Badge variant="brand">J{cycle.day}</Badge>}
    </div>
    <p className="mt-3 text-2xl font-semibold text-ink">
      <Countdown secondsLeft={cycle.secondsLeft} fetchedAt={fetchedAt} />
    </p>
    <p className="text-sm text-ink-muted" title={WIPE_SOURCES[cycle.wipeSource]}>
      Wipe le {formatDateTime(cycle.wipeAt)} · {WIPE_SHORT[cycle.wipeSource]}
    </p>
    {goal && (
      <p className="mt-2 rounded-md bg-surface-sunken px-2.5 py-1.5 text-sm text-ink">
        <span className="text-ink-subtle">Objectif du jour · </span>
        {goal}
      </p>
    )}
    {children && <div className="mt-3 flex flex-wrap gap-2">{children}</div>}
  </article>
)
