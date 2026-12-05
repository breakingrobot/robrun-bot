import type { ChartGuideLineStyle, ChartTheme } from '@tanstack/charts'
import { tooltip } from '@tanstack/charts/tooltip'

export type Series = { key: string; label: string; color: string }

export type Row = Record<string, string | number | null>

/** Thème commun : textes et grille depuis les jetons du site. */
export const THEME = {
  foreground: 'var(--ink-subtle)',
  muted: 'var(--ink-subtle)',
  grid: 'var(--line)',
  background: 'transparent',
  palette: ['var(--series-1)', 'var(--series-2)', 'var(--series-3)'],
} satisfies Partial<ChartTheme>

export const GRID = { stroke: 'var(--line)', strokeOpacity: 1 } satisfies ChartGuideLineStyle

export const TICK_LABELS = { fontSize: 12 }

export const TOOLTIP = { use: tooltip, className: 'chart-tooltip' } as const

/** Axe des montants ou quantités : sans trait, graduations sans repère. */
export const valueAxis = (format: (value: number) => string) => ({
  line: false,
  ticks: { size: 0, padding: 8, format },
  tickLabels: TICK_LABELS,
})

/** Axe des périodes (semaines, mois, jours) : étiquettes éclaircies si elles se chevauchent. */
export const periodAxis = (format: (value: string) => string) => ({
  line: false,
  ticks: { size: 0, padding: 8, format },
  tickLabels: { ...TICK_LABELS, thin: { minGap: 12 } },
})

/** Temps de jeu par jour (fiche d'un membre), en heures. */
export const PLAYTIME_SERIES: Series[] = [{ key: 'hours', label: 'Temps de jeu', color: 'var(--series-1)' }]
