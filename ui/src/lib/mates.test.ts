import { describe, expect, it } from 'vitest'

import type { MatesSearchView } from '@/api/types'
import { checkSearch, placesLeft, searchState, toggleCode } from '@/lib/mates'

const elodie = { id: '42', name: 'Elodie', avatarUrl: null }
const bruno = { id: '43', name: 'Bruno', avatarUrl: null }

const SEARCH: MatesSearchView = {
  id: 's1',
  activity: 'braquage',
  title: '💰 Braquage',
  size: 3,
  note: null,
  host: elodie,
  members: [elodie, bruno],
  status: 'ouverte',
  createdAt: '2026-12-05T20:00:00Z',
  expiresAt: '2026-12-05T21:00:00Z',
  filledAt: null,
  voiceChannelId: null,
  messageUrl: null,
  closedAt: null,
  closedBy: null,
  mine: false,
  canJoin: true,
  canLeave: false,
  canClose: false,
}

const ACTIVITIES = [
  { code: 'braquage', label: 'Braquage', emoji: '💰', size: 3 },
  { code: 'production', label: 'Culture et labo', emoji: '🌿', size: 2 },
]

describe('recherche de mates', () => {
  it('compte les places et le temps qui reste', () => {
    expect(placesLeft(SEARCH)).toBe(1)
    expect(searchState(SEARCH, Date.parse('2026-12-05T20:35:10Z'))).toStrictEqual({
      kind: 'open',
      left: 1,
      minutes: 25,
    })
    expect(searchState(SEARCH, Date.parse('2026-12-05T21:05:00Z'))).toStrictEqual({ kind: 'open', left: 1, minutes: 0 })
  })

  it('dit pourquoi une recherche est close', () => {
    const formed = { ...SEARCH, status: 'complete' as const, filledAt: '2026-12-05T20:10:00Z' }
    expect(searchState(formed, 0)).toStrictEqual({ kind: 'complete' })
    const closed = { ...SEARCH, status: 'close' as const, closedAt: '2026-12-05T20:20:00Z', closedBy: elodie }
    expect(searchState(closed, 0)).toStrictEqual({ kind: 'closed', reason: 'Close par Elodie' })
    expect(searchState({ ...closed, closedBy: null }, 0)).toStrictEqual({
      kind: 'closed',
      reason: 'Personne n’est venu à temps',
    })
    expect(searchState({ ...formed, status: 'close', closedAt: formed.filledAt }, 0)).toStrictEqual({
      kind: 'closed',
      reason: 'Groupe formé',
    })
  })

  it('vérifie une recherche avant envoi, avec les bornes du bot', () => {
    expect(checkSearch({ activity: 'braquage', size: '', note: '  banque ' }, ACTIVITIES, 2, 3)).toStrictEqual({
      ok: true,
      value: { activity: 'braquage', size: null, note: 'banque' },
    })
    expect(checkSearch({ activity: 'production', size: '3', note: '' }, ACTIVITIES, 2, 3)).toStrictEqual({
      ok: true,
      value: { activity: 'production', size: 3, note: null },
    })
    expect(checkSearch({ activity: '', size: '', note: '' }, ACTIVITIES, 2, 3)).toStrictEqual({
      ok: false,
      error: 'Choisissez une activité.',
    })
    expect(checkSearch({ activity: 'braquage', size: '4', note: '' }, ACTIVITIES, 2, 3).ok).toBe(false)
    expect(checkSearch({ activity: 'braquage', size: '', note: 'x'.repeat(101) }, ACTIVITIES, 2, 3).ok).toBe(false)
  })

  it('coche et décoche une activité suivie', () => {
    expect(toggleCode(['raid'], 'cargo')).toStrictEqual(['cargo', 'raid'])
    expect(toggleCode(['cargo', 'raid'], 'cargo')).toStrictEqual(['raid'])
  })
})
