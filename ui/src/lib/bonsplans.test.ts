import { describe, expect, it } from 'vitest'

import type { BonPlanView } from '@/api/types'
import { checkDraft, filterPlans } from '@/lib/bonsplans'

const plan = (patch: Partial<BonPlanView>): BonPlanView => ({
  id: 'p1',
  title: 'Revente au port',
  body: 'Le port rachète 20 % plus cher le soir.',
  category: 'argent',
  link: null,
  status: 'valide',
  author: { id: '42', name: 'Elodie', avatarUrl: null },
  createdAt: '2026-12-05T20:00:00Z',
  reviewedBy: null,
  reviewedAt: null,
  reviewNote: null,
  votes: 0,
  voted: false,
  mine: false,
  canVote: true,
  canReview: false,
  canWithdraw: false,
  ...patch,
})

describe('saisie d’un bon plan', () => {
  const draft = { title: ' Revente ', body: ' Le port rachète plus cher. ', category: 'argent' as const, link: ' ' }

  it('nettoie la saisie et laisse le lien facultatif', () => {
    expect(checkDraft(draft)).toStrictEqual({
      ok: true,
      value: { title: 'Revente', body: 'Le port rachète plus cher.', category: 'argent', link: null },
    })
  })

  it('applique les bornes du bot', () => {
    expect(checkDraft({ ...draft, title: 'ab' })).toStrictEqual({
      ok: false,
      error: 'Le titre tient en 3 à 80 caractères.',
    })
    expect(checkDraft({ ...draft, body: 'Court' }).ok).toBe(false)
    expect(checkDraft({ ...draft, body: 'x'.repeat(1001) }).ok).toBe(false)
    expect(checkDraft({ ...draft, category: null })).toStrictEqual({ ok: false, error: 'Choisissez une catégorie.' })
  })

  it('n’accepte qu’un lien https', () => {
    expect(checkDraft({ ...draft, link: 'http://x.io' }).ok).toBe(false)
    expect(checkDraft({ ...draft, link: 'https://x.io/a b' }).ok).toBe(false)
    expect(checkDraft({ ...draft, link: 'https://x.io/a.png' })).toMatchObject({
      ok: true,
      value: { link: 'https://x.io/a.png' },
    })
  })
})

describe('filtre des bons plans', () => {
  const plans = [
    plan({ id: 'p1', title: 'Revente au port', category: 'argent' }),
    plan({ id: 'p2', title: 'Braquage de la banque', category: 'braquage', body: 'Passez par le toit.' }),
  ]

  it('garde une catégorie, ou toutes', () => {
    expect(filterPlans(plans, 'braquage', '').map((p) => p.id)).toStrictEqual(['p2'])
    expect(filterPlans(plans, null, '').map((p) => p.id)).toStrictEqual(['p1', 'p2'])
  })

  it('cherche dans le titre et le texte, sans accents ni majuscules', () => {
    expect(filterPlans(plans, null, 'TOIT').map((p) => p.id)).toStrictEqual(['p2'])
    expect(filterPlans(plans, null, 'revente').map((p) => p.id)).toStrictEqual(['p1'])
    expect(filterPlans(plans, 'argent', 'toit')).toStrictEqual([])
  })
})
