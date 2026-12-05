import { describe, expect, it } from 'vitest'

import type { MemberRow } from '@/api/types'
import { filterMembers, INACTIVITY_CHOICES } from '@/lib/members'

const NOW = Date.parse('2026-12-05T12:00:00Z')

const row = (name: string, overrides: Partial<MemberRow> = {}): MemberRow => ({
  member: { id: name, name, avatarUrl: null },
  linked: true,
  steam: null,
  presence: null,
  playtimeWeek: 0,
  lastSessionAt: '2026-12-04T20:00:00Z',
  ...overrides,
})

const ROWS = [
  row('Kestrel'),
  row('Élodie', { lastSessionAt: '2026-11-10T20:00:00Z' }),
  row('Mira', { linked: false, lastSessionAt: null }),
  row('Nyx', { linked: null, lastSessionAt: null }),
]

const names = (rows: MemberRow[]) => rows.map((item) => item.member.name)

describe('liste des membres', () => {
  it('cherche dans le nom, sans accents', () => {
    expect(names(filterMembers(ROWS, { q: 'elo' }, NOW))).toStrictEqual(['Élodie'])
  })

  it('inactifs depuis N jours : seulement les comptes liés et visibles', () => {
    expect(names(filterMembers(ROWS, { inactifs: 7 }, NOW))).toStrictEqual(['Élodie'])
    expect(INACTIVITY_CHOICES).toContain(14)
  })

  it('non liés : ceux dont on sait qu’ils n’ont pas lié leur compte', () => {
    expect(names(filterMembers(ROWS, { nonLies: true }, NOW))).toStrictEqual(['Mira'])
  })
})
