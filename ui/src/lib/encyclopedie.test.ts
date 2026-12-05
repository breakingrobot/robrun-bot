import { describe, expect, it } from 'vitest'

import type { FicheView } from '@/api/types'
import {
  bagTotal,
  DEFENSE_MAX,
  decoderPlan,
  defenseTotal,
  heistDuration,
  heistsUsing,
  jail,
  launderedIn,
  launderingMinutes,
  levelPercent,
  parseMaterial,
  profit,
  rankHeists,
  readFicheForm,
} from '@/lib/encyclopedie'

const fiche = (patch: Partial<FicheView>): FicheView => ({
  id: patch.name ?? 'f',
  kind: 'braquage',
  name: 'Looty Bay Bank',
  price: null,
  durationSeconds: null,
  material: [],
  gives: null,
  url: null,
  notes: null,
  source: null,
  checkedOn: '2026-11-20',
  updatedBy: null,
  updatedAt: '2026-11-20T12:00:00Z',
  ...patch,
})

const STOLEN = [100, 110, 120, 135, 150]

describe('calculateur de sac', () => {
  it('additionne les objets au multiplicateur de la notoriété', () => {
    expect(levelPercent(STOLEN, 4)).toBe(135)
    expect(levelPercent(STOLEN, 9)).toBe(150)
    const lines = [
      { price: 1000, quantity: 3 },
      { price: 333, quantity: 1 },
    ]
    // (3 000 + 333) × 1,35 ligne par ligne, arrondi à l'unité comme le bot.
    expect(bagTotal(lines, 135)).toStrictEqual({ total: 4050 + 450, unknown: 0 })
  })

  it('signale les objets sans prix connu au lieu de les compter à zéro en silence', () => {
    expect(bagTotal([{ price: null, quantity: 2 }], 100)).toStrictEqual({ total: 0, unknown: 1 })
  })
})

describe('autres calculateurs', () => {
  it('prison : même règle que le cycle', () => {
    expect(jail(3_250_000, 500_000, 40)).toStrictEqual({ years: 6, nextYearIn: 250_000 })
    expect(jail(30_000_000, 500_000, 40)).toStrictEqual({ years: 40, nextYearIn: null })
    expect(jail(-5, 500_000, 40).years).toBe(0)
  })

  it('décodeurs : le moins possible, en gardant les plus forts', () => {
    expect(defenseTotal(4, [1, 0, 2], [1, 3, 5])).toBe(15)
    const all = [null, null, null]
    expect(decoderPlan(11, all, [1, 3, 5], 12)).toStrictEqual({ counts: [0, 2, 1], removed: 11, seconds: 36 })
    expect(decoderPlan(11, [5, 2, 0], [1, 3, 5], 12)?.counts).toStrictEqual([5, 2, 0])
    expect(decoderPlan(11, [1, 1, 1], [1, 3, 5], 12)).toBeNull()
    // Palier vide : sans limite, même si un autre est rempli.
    expect(decoderPlan(11, [null, null, 1], [1, 3, 5], 12)?.counts).toStrictEqual([0, 2, 1])
  })

  it('décodeurs : une défense démesurée est refusée au lieu de figer la page', () => {
    expect(decoderPlan(DEFENSE_MAX + 1, [null, null, null], [1, 1, 1], 12)).toBeNull()
    expect(decoderPlan(DEFENSE_MAX, [null, null, null], [1, 3, 5], 12)?.removed).toBe(DEFENSE_MAX)
  })

  it('blanchiment : durée et montant', () => {
    expect(launderingMinutes(162_000, 162_000)).toBe(60)
    expect(launderingMinutes(1, 162_000)).toBe(1)
    expect(launderingMinutes(1, 0)).toBeNull()
    expect(launderedIn(90, 162_000)).toBe(243_000)
  })

  it('rentabilité : classement par dollars par minute', () => {
    expect(profit(424_000, 378, 3)).toStrictEqual({ perMinute: 67_301, perPlayer: 141_333 })
    expect(profit(null, 378, 3)).toBeNull()
    const ranked = rankHeists(
      [
        fiche({ name: 'Cottage No. 5', price: 8504, durationSeconds: 74 }),
        fiche({ name: 'Looty Bay Bank', price: 424_000, durationSeconds: 378 }),
        fiche({ name: 'Musée' }),
        fiche({ name: 'Drill', kind: 'objet', price: 10, durationSeconds: 1 }),
      ],
      3,
    )
    expect(ranked.map((row) => row.fiche.name)).toStrictEqual(['Looty Bay Bank', 'Cottage No. 5'])
  })

  it('clés : braquages qui les demandent', () => {
    const list = [
      fiche({ name: 'Police Station', material: ['Keycard'] }),
      fiche({ name: 'Bank', material: ['keycard'] }),
    ]
    expect(heistsUsing(list, 'Keycard')).toStrictEqual(['Police Station', 'Bank'])
    expect(heistDuration(378)).toBe('6 min 18 s')
    expect(heistDuration(45)).toBe('45 s')
  })
})

describe('formulaire de fiche', () => {
  const empty = {
    kind: 'braquage' as const,
    name: '',
    price: '',
    duration: '',
    material: '',
    gives: '',
    url: '',
    notes: '',
    source: '',
  }

  it('lit le matériel ligne par ligne ou séparé par des virgules', () => {
    expect(parseMaterial('ID Card, Drill\n Mini Drill \n')).toStrictEqual(['ID Card', 'Drill', 'Mini Drill'])
  })

  it('laisse vide ce qui est inconnu et lit les durées « 6:18 »', () => {
    const read = readFicheForm({ ...empty, name: ' Banque ', price: '424 000', duration: '6:18' })
    expect(read).toStrictEqual({
      ok: true,
      input: {
        kind: 'braquage',
        name: 'Banque',
        price: 424_000,
        durationSeconds: 378,
        material: [],
        gives: null,
        url: null,
        notes: null,
        source: null,
      },
    })
  })

  it('dit quoi corriger', () => {
    expect(readFicheForm(empty)).toStrictEqual({ ok: false, errors: { name: 'Indiquez le nom.' } })
    const map = readFicheForm({ ...empty, kind: 'carte', name: 'Ville', url: 'ftp://x' })
    expect(map.ok ? null : map.errors.url).toBe('Lien en https://.')
    const wrong = readFicheForm({ ...empty, name: 'B', price: 'beaucoup', duration: '6 min' })
    expect(wrong.ok ? null : Object.keys(wrong.errors).toSorted()).toStrictEqual(['duration', 'price'])
  })
})
