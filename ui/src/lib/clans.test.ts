import { describe, expect, it } from 'vitest'

import type { ClanSummaryView } from '@/api/types'
import { checkClan, checkClash, clanLabel, filterClans, tallyLabel } from '@/lib/clans'

const clan = (patch: Partial<ClanSummaryView>): ClanSummaryView => ({
  id: 'c1',
  name: 'Les Krakens',
  tag: 'KRA',
  status: 'hostile',
  statusChangedAt: '2026-12-01T20:00:00Z',
  tally: { victories: 0, defeats: 0, draws: 0 },
  lastClashAt: null,
  notes: 0,
  ...patch,
})

describe('clanLabel', () => {
  it('place le tag entre crochets devant le nom', () => {
    expect(clanLabel({ name: 'Les Krakens', tag: 'KRA' })).toBe('[KRA] Les Krakens')
    expect(clanLabel({ name: 'Zoo', tag: null })).toBe('Zoo')
  })
})

describe('checkClan', () => {
  it('borne le nom et le tag comme le bot', () => {
    expect(checkClan({ name: '  Les   Krakens ', tag: ' [KRA] ' })).toStrictEqual({
      ok: true,
      value: { name: 'Les Krakens', tag: 'KRA' },
    })
    expect(checkClan({ name: 'Zoo', tag: '' })).toStrictEqual({ ok: true, value: { name: 'Zoo', tag: null } })
    expect(checkClan({ name: ' ', tag: '' })).toStrictEqual({
      ok: false,
      error: 'Le nom du clan tient en 1 à 40 caractères.',
    })
    for (const tag of ['K', 'K.R.A', 'KRAKENS99']) expect(checkClan({ name: 'Zoo', tag })).toMatchObject({ ok: false })
  })
})

describe('checkClash', () => {
  it('refuse une date future et une précision trop longue', () => {
    const now = Date.parse('2026-12-05T20:00:00Z')
    expect(checkClash({ date: '', time: '', note: ' 3v3 ' }, now)).toStrictEqual({
      ok: true,
      value: { date: null, time: null, note: '3v3' },
    })
    expect(checkClash({ date: '2026-12-04', time: '21:30', note: '' }, now)).toStrictEqual({
      ok: true,
      value: { date: '2026-12-04', time: '21:30', note: null },
    })
    expect(checkClash({ date: '2026-12-06', time: '', note: '' }, now)).toStrictEqual({
      ok: false,
      error: 'Un affrontement se note une fois passé : la date est dans le futur.',
    })
    expect(checkClash({ date: '', time: '', note: 'x'.repeat(201) }, now)).toMatchObject({ ok: false })
  })
})

describe('filterClans', () => {
  const clans = [
    clan({ id: 'c1' }),
    clan({ id: 'c2', name: 'Zoo', tag: null, status: 'allie' }),
    clan({ id: 'c3', name: 'Les Rats', tag: 'RAT', status: 'treve' }),
  ]

  it('filtre par statut et par nom ou tag, sans tenir compte des accents ni de la casse', () => {
    expect(filterClans(clans, 'tous', '').map((c) => c.id)).toStrictEqual(['c1', 'c2', 'c3'])
    expect(filterClans(clans, 'allie', '').map((c) => c.id)).toStrictEqual(['c2'])
    expect(filterClans(clans, 'tous', 'rat').map((c) => c.id)).toStrictEqual(['c3'])
    expect(filterClans(clans, 'tous', 'KRAKÈNS').map((c) => c.id)).toStrictEqual(['c1'])
    expect(filterClans(clans, 'hostile', 'zoo')).toStrictEqual([])
  })
})

describe('tallyLabel', () => {
  it('résume le bilan, ou son absence', () => {
    expect(tallyLabel({ victories: 2, defeats: 1, draws: 0 })).toBe('2 victoires · 1 défaite · 0 nul')
    expect(tallyLabel({ victories: 0, defeats: 0, draws: 0 })).toBe('Aucun affrontement connu')
  })
})
