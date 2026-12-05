import type { OpView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { clock, countdownTarget, missingPlaces, opWhen, phaseAt, sameDay } from '@/lib/guerre'
import { phaseLabel, sizeLabel } from '@/lib/ops'
import { cn } from '@/lib/utils'

export type OpHeadlineProps = { op: OpView; now: number }

/** Titre de l'op, phase en cours, compte à rebours en grands chiffres et places manquantes. */
export const OpHeadline = ({ op, now }: OpHeadlineProps) => {
  const phase = phaseAt(op.phases, now)
  const target = countdownTarget(op, now)
  const missing = missingPlaces(op)
  const conflict = op.phases.length > 0
  return (
    <header className="flex flex-wrap items-end justify-between gap-x-8 gap-y-3">
      <div className="min-w-0">
        <h1 className="truncate text-3xl font-bold text-ink lg:text-5xl [@media(max-height:50rem)]:lg:text-4xl">
          {op.label}
        </h1>
        <div className="mt-2 flex flex-wrap items-center gap-2 text-lg text-ink-muted">
          {phase && (
            <Badge variant={phase === 'combat' ? 'danger' : 'brand'} className="px-3 py-1 text-base">
              {phaseLabel(op.kind, phase)} en cours
            </Badge>
          )}
          <span>
            {conflict ? 'Combat' : 'Début'} {sameDay(op.startsAt, now) ? 'à ' : ''}
            {opWhen(op.startsAt, now)}
          </span>
          <span>· {sizeLabel(conflict, op.size)}</span>
          {op.server && <span>· {op.server}</span>}
        </div>
      </div>
      <div className="flex flex-wrap items-end gap-x-8 gap-y-2">
        {missing !== null && (
          <p
            className={cn(
              'text-xl font-semibold whitespace-nowrap lg:text-3xl',
              missing > 0 ? 'text-danger' : 'text-staff',
            )}
          >
            {missing > 0 ? `Il manque ${missing} place${missing > 1 ? 's' : ''}` : 'Effectif au complet'}
          </p>
        )}
        <div role="timer" aria-live="off" className="text-right">
          <p className="text-lg text-ink-muted">{target.label}</p>
          {target.at !== null && (
            <p className="font-mono text-5xl leading-none font-bold text-ink tabular-nums sm:text-6xl lg:text-8xl [@media(max-height:50rem)]:lg:text-6xl">
              {clock(target.at - now)}
            </p>
          )}
        </div>
      </div>
    </header>
  )
}
