import { barY, crosshair, defineChart } from '@tanstack/charts'
import { scaleBand } from '@tanstack/charts/scales/band'
import { scaleLinear } from '@tanstack/charts/scales/linear'
import { Chart } from '@tanstack/react-charts/tooltip'

import type { MemberSheet } from '@/api/types'
import { GRID, periodAxis, PLAYTIME_SERIES, THEME, TOOLTIP, valueAxis } from '@/lib/charts'
import { formatDay, formatDuration, formatShortDay } from '@/lib/format'
import { ChartDataTable } from '@/molecules/ChartDataTable'

export type PlaytimeChartProps = { days: MemberSheet['playtimeByDay']; height?: number }

/** Temps de jeu des 30 derniers jours, une barre par jour de Paris. */
export const PlaytimeChart = ({ days, height = 220 }: PlaytimeChartProps) => {
  const rows = days.map((item) => ({
    day: item.day,
    hours: Math.round((item.seconds / 3600) * 10) / 10,
    seconds: item.seconds,
  }))
  const definition = defineChart({
    marks: [
      crosshair({ x: { band: { fill: 'var(--surface-sunken)', fillOpacity: 1 } }, y: false }),
      barY(rows, { x: 'day', y: 'hours', fill: 'var(--series-1)', radius: { end: 3 }, maxThickness: 18 }),
    ],
    scales: {
      x: { scale: () => scaleBand<string>().padding(0.25), axis: periodAxis(formatShortDay) },
      y: { scale: scaleLinear, nice: true, grid: GRID, axis: valueAxis((value) => `${value} h`) },
    },
    theme: THEME,
    focus: 'group-x',
    maxFocusDistance: Number.POSITIVE_INFINITY,
    focusRing: false,
    tooltip: { ...TOOLTIP, anchor: 'group-center' },
  })
  return (
    <>
      <Chart
        definition={definition}
        height={height}
        className="chart"
        ariaLabel="Temps de jeu par jour sur les 30 derniers jours"
        renderTooltipBody={({ points }) => {
          const row = points[0]?.datum
          if (!row) return null
          return (
            <div className="grid gap-0.5 text-sm">
              <span className="font-medium">{formatDay(row.day)}</span>
              <span className="tabular-nums">{formatDuration(row.seconds)}</span>
            </div>
          )
        }}
      />
      <ChartDataTable
        rows={rows}
        xKey="day"
        series={PLAYTIME_SERIES}
        formatLabel={formatDay}
        formatValue={(hours) => formatDuration(hours * 3600)}
      />
    </>
  )
}
