import { describe, expect, it } from 'vitest'

import type { SanctionView } from '@/api/types'
import { checkReason, deliveryText, LIFT_REASON_MAX, REASON_MAX, tallyText } from '@/lib/sanctions'

const SANCTION: Pick<SanctionView, 'kind' | 'notified'> = { kind: 'avertissement', notified: null }

describe('sanctions', () => {
  it('résume les sanctions d’un membre comme le bot', () => {
    expect(tallyText({ activeWarnings: 2, notes: 1, lifted: 1 })).toBe('2 avertissements actifs · 1 note · 1 levée')
    expect(tallyText({ activeWarnings: 1, notes: 0, lifted: 3 })).toBe('1 avertissement actif · 3 levées')
    expect(tallyText({ activeWarnings: 0, notes: 0, lifted: 0 })).toBe('Aucune sanction')
  })

  it('dit si le membre a été prévenu de son avertissement', () => {
    expect(deliveryText({ ...SANCTION, notified: true })).toBe('Prévenu en message privé')
    expect(deliveryText({ ...SANCTION, notified: false })).toMatch(/refusé/u)
    expect(deliveryText(SANCTION)).toBe('Pas prévenu')
    expect(deliveryText({ kind: 'note', notified: null })).toBeNull()
  })

  it('contrôle le motif avec les bornes du bot', () => {
    expect(checkReason('   ', REASON_MAX)).toBe('Indiquez le motif.')
    expect(checkReason('é'.repeat(REASON_MAX), REASON_MAX)).toBeNull()
    expect(checkReason('x'.repeat(LIFT_REASON_MAX + 1), LIFT_REASON_MAX)).toBe('500 caractères au plus.')
  })
})
