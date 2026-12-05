import type { Heatmap, HeatCell } from '@/api/types'
import { Card } from '@/atoms/Card'
import { formatDate, formatDuration, plural } from '@/lib/format'
import { bestSlots, heatGrid, heatLevel, WEEKDAYS } from '@/lib/heatmap'
import { cn } from '@/lib/utils'
import { EmptyState } from '@/molecules/EmptyState'
import { Section } from '@/molecules/Section'

/** Teinte de chaque niveau d'intensité (0 = personne). */
const LEVELS = ['bg-surface-sunken', 'bg-brand/20', 'bg-brand/45', 'bg-brand/70', 'bg-brand'] as const

const slotLabel = (cell: HeatCell) => `${WEEKDAYS[cell.weekday] ?? ''} ${cell.hour} h – ${(cell.hour + 1) % 24} h`

const cellTitle = (cell: HeatCell) =>
  `${slotLabel(cell)} : ${plural(cell.players, 'membre', 'membres')}, ${formatDuration(cell.seconds)} de jeu cumulé`

export type ActiviteViewProps = { heatmap: Heatmap }

export const ActiviteView = ({ heatmap }: ActiviteViewProps) => {
  const grid = heatGrid(heatmap.cells)
  const max = Math.max(0, ...heatmap.cells.map((cell) => cell.players))
  const best = bestSlots(heatmap.cells, 5)
  if (max === 0) {
    return (
      <EmptyState title="Aucune partie sur la période">
        Le bot compte les parties des membres qui ont lié leur compte Steam.
      </EmptyState>
    )
  }
  return (
    <div className="grid gap-8">
      <Section
        title="Carte de chaleur"
        description={`Membres différents vus en jeu, par jour et par heure, du ${formatDate(heatmap.from)} au ${formatDate(heatmap.to)}.`}
      >
        <Card className="px-3 py-4 sm:px-4">
          <div
            role="table"
            aria-label="Membres en jeu par jour de la semaine et par heure"
            className="grid grid-cols-[2.5rem_repeat(24,minmax(0,1fr))] gap-0.5 text-[10px] sm:grid-cols-[4.5rem_repeat(24,minmax(0,1fr))] sm:gap-1 sm:text-xs"
          >
            <div role="row" className="contents">
              <span role="columnheader" className="sr-only">
                Jour
              </span>
              {Array.from({ length: 24 }, (_, hour) => (
                <span key={hour} role="columnheader" className="text-center text-ink-subtle tabular-nums">
                  {hour % 3 === 0 ? hour : <span className="sr-only">{hour}</span>}
                </span>
              ))}
            </div>
            {grid.map((row, weekday) => (
              <div key={WEEKDAYS[weekday]} role="row" className="contents">
                <span role="rowheader" className="self-center truncate text-ink-muted">
                  <span className="sm:hidden">{WEEKDAYS[weekday]?.slice(0, 3)}</span>
                  <span className="hidden sm:inline">{WEEKDAYS[weekday]}</span>
                </span>
                {row.map((cell) => (
                  <span
                    key={cell.hour}
                    role="cell"
                    title={cellTitle(cell)}
                    aria-label={cellTitle(cell)}
                    className={cn('aspect-square rounded-[3px]', LEVELS[heatLevel(cell.players, max)])}
                  />
                ))}
              </div>
            ))}
          </div>
          <div className="mt-3 flex items-center justify-end gap-1.5 text-xs text-ink-subtle" aria-hidden>
            Moins
            {LEVELS.map((level) => (
              <span key={level} className={cn('size-3 rounded-[3px]', level)} />
            ))}
            Plus
          </div>
        </Card>
      </Section>
      <Section title="Créneaux les plus fréquentés" description="Pour caler les sessions du clan.">
        <Card className="py-0">
          <ol className="divide-y">
            {best.map((cell, index) => (
              <li key={`${cell.weekday}-${cell.hour}`} className="flex items-center gap-3 px-4 py-2.5 text-sm">
                <span className="w-5 text-right text-ink-subtle tabular-nums">{index + 1}</span>
                <span className="font-medium text-ink">{slotLabel(cell)}</span>
                <span className="ml-auto text-ink-muted">{plural(cell.players, 'membre', 'membres')}</span>
              </li>
            ))}
          </ol>
        </Card>
      </Section>
    </div>
  )
}
