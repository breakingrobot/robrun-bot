import { describe, expect, it } from 'vitest'

import type { CibleView } from '@/api/types'
import { checkCible, filterCibles, STATUS_LABELS } from '@/lib/cibles'

const cible = (patch: Partial<CibleView> = {}): CibleView => ({
  id: 'c1',
  name: 'Entrepôt',
  district: 3,
  colony: 12,
  plot: '7B',
  clan: '[KRA]',
  notes: null,
  label: 'District 3 · colonie 12 · terrain 7B',
  status: 'reperee',
  serverId: 'EU-0 1810',
  captures: [1, 2],
  votes: 2,
  mine: false,
  opId: null,
  threadUrl: null,
  createdBy: { id: '42', name: 'Elodie', avatarUrl: null },
  createdAt: '2026-12-02T10:00:00Z',
  updatedBy: { id: '42', name: 'Elodie', avatarUrl: null },
  updatedAt: '2026-12-02T10:00:00Z',
  closedAt: null,
  canEdit: false,
  ...patch,
})

describe('filterCibles', () => {
  const open = cible({ id: 'ouverte' })
  const raided = cible({ id: 'raidee', status: 'raidee' })
  const wiped = cible({ id: 'close', closedAt: '2026-12-08T17:00:00Z' })

  it('sépare les cibles du cycle et les archives du wipe, dans l’ordre reçu', () => {
    expect(filterCibles([open, wiped, raided], { etat: 'ouvertes' }).map((c) => c.id)).toStrictEqual([
      'ouverte',
      'raidee',
    ])
    expect(filterCibles([open, wiped, raided], { etat: 'archives' }).map((c) => c.id)).toStrictEqual(['close'])
  })

  it('filtre par statut', () => {
    expect(filterCibles([open, raided], { etat: 'ouvertes', statut: 'raidee' }).map((c) => c.id)).toStrictEqual([
      'raidee',
    ])
    expect(STATUS_LABELS.planifiee).toBe('Planifiée')
  })
})

describe('checkCible', () => {
  const draft = { name: ' Entrepôt ', district: '3', colony: '12', plot: ' 7B ', clan: '', notes: '  ' }

  it('prépare le corps de la requête', () => {
    expect(checkCible(draft)).toStrictEqual({
      ok: true,
      value: { name: 'Entrepôt', district: 3, colony: 12, plot: '7B', clan: '', notes: '' },
    })
  })

  it('dit ce qui ne va pas, avec les bornes du bot', () => {
    expect(checkCible({ ...draft, name: ' ' })).toStrictEqual({
      ok: false,
      error: 'Donnez un nom à la cible (60 caractères au plus).',
    })
    expect(checkCible({ ...draft, district: '11' })).toStrictEqual({ ok: false, error: 'Le district va de 1 à 10.' })
    expect(checkCible({ ...draft, colony: 'x' })).toStrictEqual({ ok: false, error: 'La colonie va de 1 à 51.' })
    expect(checkCible({ ...draft, notes: 'n'.repeat(1001) })).toStrictEqual({
      ok: false,
      error: 'Les notes tiennent en 1000 caractères.',
    })
  })
})
