import { describe, expect, it } from 'vitest'

import { checkSummary, STATUS_LABELS, SUMMARY_MAX, summaryAction } from '@/lib/annonces'

describe('checkSummary', () => {
  it('retire les espaces de bord et accepte un résumé vide (retrait)', () => {
    expect(checkSummary('  Raids rééquilibrés.  ')).toStrictEqual({ ok: true, value: 'Raids rééquilibrés.' })
    expect(checkSummary('   ')).toStrictEqual({ ok: true, value: '' })
  })

  it('compte les caractères comme le bot', () => {
    expect(checkSummary('é'.repeat(SUMMARY_MAX))).toStrictEqual({ ok: true, value: 'é'.repeat(SUMMARY_MAX) })
    // Un émoji compte pour un caractère, pas deux.
    expect(checkSummary('🛡️'.repeat(400)).ok).toBe(true)
    expect(checkSummary('x'.repeat(SUMMARY_MAX + 1))).toStrictEqual({
      ok: false,
      error: 'Le résumé tient en 1000 caractères au plus.',
    })
  })
})

describe('summaryAction', () => {
  it('dit ce que fera l’enregistrement', () => {
    expect(summaryAction(null, '')).toBe('none')
    expect(summaryAction(null, ' Nouveau ')).toBe('write')
    expect(summaryAction('Ancien', 'Ancien ')).toBe('none')
    expect(summaryAction('Ancien', 'Corrigé')).toBe('write')
    expect(summaryAction('Ancien', '  ')).toBe('remove')
  })
})

describe('STATUS_LABELS', () => {
  it('nomme chaque état', () => {
    expect(STATUS_LABELS.publiee).toBe('Publiée sur Discord')
    expect(Object.keys(STATUS_LABELS)).toHaveLength(3)
  })
})
