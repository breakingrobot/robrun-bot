// Carte de chaleur des heures de jeu : grille jour × heure (heure de Paris), niveaux d'intensité,
// créneaux les plus fréquentés.

import type { HeatCell } from '@/api/types'

export const WEEKDAYS = ['Lundi', 'Mardi', 'Mercredi', 'Jeudi', 'Vendredi', 'Samedi', 'Dimanche'] as const

/** 7 lignes (lundi d'abord) de 24 cases ; une case absente de la réponse compte pour zéro. */
export const heatGrid = (cells: readonly HeatCell[]): HeatCell[][] =>
  WEEKDAYS.map((_day, weekday) =>
    Array.from(
      { length: 24 },
      (_cell, hour) =>
        cells.find((item) => item.weekday === weekday && item.hour === hour) ?? {
          weekday,
          hour,
          players: 0,
          seconds: 0,
        },
    ),
  )

/** Niveau 0 (personne) à 4 (le plus fréquenté), relatif au maximum de la période. */
export const heatLevel = (players: number, max: number): 0 | 1 | 2 | 3 | 4 => {
  if (players <= 0 || max <= 0) return 0
  return Math.max(1, Math.min(4, Math.ceil((players / max) * 4))) as 1 | 2 | 3 | 4
}

/** Les `count` créneaux où le plus de membres jouent (temps de jeu pour départager). */
export const bestSlots = (cells: readonly HeatCell[], count: number): HeatCell[] =>
  cells
    .filter((item) => item.players > 0)
    .toSorted((a, b) => b.players - a.players || b.seconds - a.seconds || a.weekday - b.weekday || a.hour - b.hour)
    .slice(0, count)
