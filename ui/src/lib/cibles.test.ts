import { describe, expect, it } from 'vitest'

import type { CibleView } from '@/api/types'
import { checkCible, filterCibles, STATUS_LABELS } from '@/lib/cibles'

const cible = (patch: Partial<CibleView> = {}): CibleView => ({
  id: 'c1',
  name: 'Entrepôt',
  district: { id: 'd1', name: 'Fall Rock', tier: 2, label: 'Fall Rock T2' },
  colony: 12,
  clan: '[KRA]',
  notes: null,
  label: 'Fall Rock T2 · colonie 12',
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
  const rock = { id: 'd1', name: 'Fall Rock', tier: 2, label: 'Fall Rock T2' }
  const draft = { name: ' Entrepôt ', district: 'Fall Rock T2', tier: '', colony: '12', clan: '', notes: '  ' }

  it('prépare le corps de la requête, sans terrain', () => {
    expect(checkCible(draft, [rock])).toStrictEqual({
      ok: true,
      value: { name: 'Entrepôt', district: 'Fall Rock', tier: null, colony: 12, clan: '', notes: '' },
    })
    // District vide : celui de la fiche reste (ancienne cible à district numéroté, par exemple).
    expect(checkCible({ ...draft, district: '' }, [rock])).toMatchObject({ ok: true, value: { district: '' } })
  })

  it('dit ce qui ne va pas, avec les règles du bot', () => {
    expect(checkCible({ ...draft, name: ' ' }, [rock])).toStrictEqual({
      ok: false,
      error: 'Donnez un nom à la cible (60 caractères au plus).',
    })
    expect(checkCible({ ...draft, district: 'Iron Gate' }, [rock])).toStrictEqual({
      ok: false,
      error: '« Iron Gate » est un nouveau district : précisez son niveau (T1, T2 ou T3).',
    })
    expect(checkCible({ ...draft, colony: 'x' }, [rock])).toStrictEqual({
      ok: false,
      error: 'La colonie va de 1 à 51.',
    })
    expect(checkCible({ ...draft, notes: 'n'.repeat(1001) }, [rock])).toStrictEqual({
      ok: false,
      error: 'Les notes tiennent en 1000 caractères.',
    })
  })
})
