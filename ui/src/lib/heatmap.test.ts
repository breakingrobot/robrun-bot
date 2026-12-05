import { describe, expect, it } from 'vitest'

import type { HeatCell } from '@/api/types'
import { bestSlots, heatGrid, heatLevel, WEEKDAYS } from '@/lib/heatmap'

const cell = (weekday: number, hour: number, players: number): HeatCell => ({
  weekday,
  hour,
  players,
  seconds: players * 3600,
})

describe('carte de chaleur', () => {
  it('range les cases par jour (lundi d’abord) et par heure, cases manquantes à zéro', () => {
    const grid = heatGrid([cell(6, 23, 4), cell(0, 0, 2)])
    expect(grid).toHaveLength(7)
    expect(grid[0]).toHaveLength(24)
    expect(grid[0]?.[0]?.players).toBe(2)
    expect(grid[6]?.[23]?.players).toBe(4)
    expect(grid[3]?.[12]?.players).toBe(0)
  })

  it('la semaine commence le lundi', () => {
    expect(WEEKDAYS[0]).toBe('Lundi')
    expect(WEEKDAYS).toHaveLength(7)
  })

  it('cinq niveaux d’intensité, relatifs au maximum', () => {
    expect(heatLevel(0, 10)).toBe(0)
    expect(heatLevel(1, 10)).toBe(1)
    expect(heatLevel(10, 10)).toBe(4)
    expect(heatLevel(5, 0)).toBe(0)
  })

  it('meilleurs créneaux : les plus fréquentés, ex æquo départagés par le temps de jeu', () => {
    const cells = [cell(4, 21, 6), cell(5, 22, 6), cell(1, 20, 3), { ...cell(5, 22, 6), hour: 23, seconds: 1 }]
    expect(bestSlots(cells, 2).map((item) => `${item.weekday}-${item.hour}`)).toStrictEqual(['4-21', '5-22'])
    expect(bestSlots([cell(0, 0, 0)], 3)).toStrictEqual([])
  })
})
