import { describe, expect, it } from 'vitest'

import type { OpKindInfo } from '@/api/types'

import { absencePeriod, formDefaults, parisParts, phaseLabel, sizeLabel } from './ops'

const commerce: OpKindInfo = {
  kind: 'commerce',
  label: 'Conflit de commerce',
  emoji: '🏪',
  conflict: true,
  defaultSize: 3,
  sizes: [3, 6, 12],
  nextCombat: '2026-12-05T16:30:00Z',
}

describe('ops', () => {
  it('donne le jour et l’heure de Paris d’un instant', () => {
    expect(parisParts('2026-12-05T16:30:00Z')).toStrictEqual({ date: '2026-12-05', time: '17:30' })
    // Heure d'été, et passage de minuit à Paris.
    expect(parisParts('2026-07-01T22:15:00Z')).toStrictEqual({ date: '2026-07-02', time: '00:15' })
  })

  it('pré-remplit le formulaire avec le prochain combat d’un conflit', () => {
    expect(formDefaults(commerce, '2026-12-04')).toStrictEqual({ date: '2026-12-05', time: '17:30', size: '3' })
    const raid: OpKindInfo = { ...commerce, kind: 'raid', conflict: false, defaultSize: null, nextCombat: null }
    expect(formDefaults(raid, '2026-12-04')).toStrictEqual({ date: '2026-12-04', time: '', size: '' })
  })

  it('nomme les phases', () => {
    expect(phaseLabel('commerce', 'encheres')).toBe('Enchères')
    expect(phaseLabel('district', 'encheres')).toBe('Revendications')
    expect(phaseLabel('district', 'combat')).toBe('Combat')
  })

  it('nomme les effectifs', () => {
    expect(sizeLabel(true, 3)).toBe('3v3')
    expect(sizeLabel(false, 1)).toBe('1 joueur')
    expect(sizeLabel(false, null)).toBe('Effectif libre')
  })

  it('décrit une période d’absence', () => {
    expect(absencePeriod({ startsOn: '2026-12-24', endsOn: '2026-12-24' })).toMatch(/^le 24 déc\.? 2026$/u)
    expect(absencePeriod({ startsOn: '2026-12-24', endsOn: '2027-01-02' })).toMatch(/^du 24 déc.+ au 2 janv.+2027$/u)
  })
})
