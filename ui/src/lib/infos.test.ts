import { describe, expect, it } from 'vitest'

import type { InfoPanel, InfoPanelUpdate } from '@/api/types'
import { BODY_MAX, checkInfoPanel, CLOSED_TITLE, savedMessage, shownPanel, TITLE_MAX } from '@/lib/infos'

const draft: InfoPanelUpdate = {
  title: ' Règles ',
  body: '1. Respect.\n\t2. Pas de triche.',
  imageUrl: '',
  footer: '',
  open: true,
}

const panel = (kind: InfoPanel['kind']): InfoPanel => ({
  ...draft,
  kind,
  label: kind,
  channelId: null,
  channelName: null,
  defaultTitle: 'Titre par défaut',
  defaultBody: 'Texte par défaut',
  defaultFooter: kind === 'reglement' ? 'En restant sur le serveur, tu acceptes ce règlement.' : null,
  updatedAt: null,
  updatedBy: null,
  published: false,
  publishProblem: null,
})

describe('saisie des panneaux d’information', () => {
  it('nettoie la saisie et ne garde le pied de page que sous le règlement', () => {
    expect(checkInfoPanel('reglement', { ...draft, footer: ' Bienvenue ' })).toStrictEqual({
      ok: true,
      value: { ...draft, title: 'Règles', footer: 'Bienvenue' },
    })
    const help = checkInfoPanel('aide', { ...draft, footer: 'Ignoré', open: false })
    expect(help.ok && help.value).toMatchObject({ footer: '', open: true })
  })

  it('borne chaque champ comme le bot', () => {
    expect(checkInfoPanel('aide', { ...draft, body: 'é'.repeat(BODY_MAX) }).ok).toBe(true)
    expect(checkInfoPanel('aide', { ...draft, body: 'x'.repeat(BODY_MAX + 1) })).toMatchObject({ ok: false })
    expect(checkInfoPanel('aide', { ...draft, title: 'x'.repeat(TITLE_MAX + 1) })).toMatchObject({ ok: false })
  })

  it('refuse les images hors https et les caractères invisibles', () => {
    for (const bad of ['http://x.org/a.png', 'https://', 'https:///a.png', 'https://x.org/a b.png']) {
      expect(checkInfoPanel('reglement', { ...draft, imageUrl: bad })).toMatchObject({ ok: false })
    }
    expect(checkInfoPanel('reglement', { ...draft, imageUrl: 'https://cdn.example.org/a.png' }).ok).toBe(true)
    expect(checkInfoPanel('reglement', { ...draft, title: 'Règles‮' })).toMatchObject({ ok: false })
  })
})

describe('aperçu d’un panneau', () => {
  it('reprend les textes par défaut quand un champ est vide', () => {
    expect(shownPanel(panel('reglement'), { ...draft, title: '', body: '' })).toStrictEqual({
      title: 'Titre par défaut',
      body: 'Texte par défaut',
      footer: 'En restant sur le serveur, tu acceptes ce règlement.',
      button: '✅ J’accepte',
    })
  })

  it('montre un recrutement fermé sans bouton', () => {
    const shown = shownPanel(panel('recrutement'), { ...draft, open: false })
    expect(shown).toMatchObject({ title: CLOSED_TITLE, button: null })
  })
})

const board = (publishProblem: string | null) => ({
  panels: [{ ...panel('reglement'), publishProblem }, panel('aide')],
  acceptRole: null,
  acceptances: { total: 0, recent: [] },
  ticketsEnabled: true,
})

describe('enregistrement d’un panneau', () => {
  it('avertit quand le bot n’a pas pu publier le panneau, ou le mettre à jour', () => {
    const problem =
      'Le bot ne peut pas publier le panneau Règlement dans #règlement : il lui manque « Envoyer des messages ».'
    expect(savedMessage(board(problem), 'reglement')).toStrictEqual({
      warning: `Panneau enregistré, mais non publié sur Discord : ${problem}`,
    })
    const stale = { ...board(problem), panels: [{ ...panel('reglement'), published: true, publishProblem: problem }] }
    expect(savedMessage(stale, 'reglement')).toStrictEqual({
      warning: `Panneau enregistré, mais pas à jour sur Discord : ${problem}`,
    })
    expect(savedMessage(board(problem), 'aide')).toBe('Panneau enregistré : il se met à jour sur Discord.')
    expect(savedMessage(board(null), 'reglement')).toBe('Panneau enregistré : il se met à jour sur Discord.')
  })
})
