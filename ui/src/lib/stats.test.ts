import { describe, expect, it } from 'vitest'

import type { StatsBoardView, StatsCycle } from '@/api/types'
import { categoryHint, checkYears, myLine, periodOptions, successRate } from '@/lib/stats'

const line = (id: string, rank: number) => ({
  rank,
  member: { id, name: id, avatarUrl: null },
  value: 10,
  display: '10',
})

describe('classements', () => {
  it('les années de prison restent dans les bornes d’un wipe', () => {
    expect(checkYears('40')).toStrictEqual({ years: 40 })
    expect(checkYears(' 0 ')).toStrictEqual({ years: 0 })
    expect(checkYears('41')).toStrictEqual({ error: 'Indiquez entre 0 et 40 ans de prison (le maximum d’un wipe).' })
    expect(['-1', '2,5', ''].map((raw) => 'error' in checkYears(raw))).toStrictEqual([true, true, true])
  })

  it('le taux de réussite ignore une période sans résultat', () => {
    expect(successRate(3, 1)).toBe(75)
    expect(successRate(1, 2)).toBe(33)
    expect(successRate(0, 0)).toBeNull()
  })

  it('retrouve la ligne de la personne connectée', () => {
    const board: StatsBoardView = {
      category: 'defenses',
      label: 'Défenses rejointes',
      lowerIsBetter: false,
      lines: [line('1', 1), line('2', 2)],
    }
    expect(myLine(board, '2')?.rank).toBe(2)
    expect(myLine(board, '3')).toBeUndefined()
  })

  it('propose les cycles puis tous les temps', () => {
    const cycles: StatsCycle[] = [
      { id: 'c1', label: 'Cycle EU-0 1810', openedAt: '2026-12-01T18:00:00Z', active: true },
      { id: 'c0', label: 'Cycle EU-0 1700', openedAt: '2026-11-24T18:00:00Z', active: false },
    ]
    expect(periodOptions(cycles)).toStrictEqual([
      { value: 'c1', label: 'Cycle EU-0 1810 (en cours)' },
      { value: 'c0', label: 'Cycle EU-0 1700' },
      { value: 'tout', label: 'Tous les temps' },
    ])
  })

  it('dit ce que compte chaque classement, le temps Steam valant pour tous les temps', () => {
    expect(categoryHint('reactivite', 2)).toBe(
      'Délai médian entre l’alerte et « J’arrive » : le plus rapide en tête. À partir de 2 défenses.',
    )
    expect(categoryHint('temps_steam', 2)).toBe(
      'Temps total du compte Steam, relevé chaque jour, quelle que soit la période : détails de jeu privés et comptes masqués exclus. Le temps mesuré par le bot reste celui des cycles.',
    )
    expect(categoryHint('temps_de_jeu', 2)).toBe('Temps passé en jeu mesuré par le bot, compte Steam lié.')
  })
})
