import { describe, expect, it } from 'vitest'

import type { PublicPageUpdate } from '@/api/types'
import { checkPublicPage, NAME_MAX, paragraphs, previewOf, TEXT_MAX } from '@/lib/page-publique'

const draft: PublicPageUpdate = {
  enabled: true,
  name: '  Les Robots ',
  logoUrl: '',
  text: 'Bonjour',
  showHeadcount: true,
  applyUrl: 'https://discord.gg/robots',
}

describe('checkPublicPage', () => {
  it('garde une saisie complète, sans espaces autour', () => {
    expect(checkPublicPage(draft)).toStrictEqual({ ok: true, value: { ...draft, name: 'Les Robots' } })
  })

  it('borne les longueurs comme le bot', () => {
    expect(checkPublicPage({ ...draft, name: 'x'.repeat(NAME_MAX) }).ok).toBe(true)
    expect(checkPublicPage({ ...draft, name: 'x'.repeat(NAME_MAX + 1) })).toMatchObject({ ok: false })
    expect(checkPublicPage({ ...draft, text: 'x'.repeat(TEXT_MAX + 1) })).toMatchObject({ ok: false })
  })

  it('refuse les caractères invisibles ou qui retournent le texte', () => {
    expect(checkPublicPage({ ...draft, name: 'Robots\u202Estobor' })).toMatchObject({ ok: false })
    expect(checkPublicPage({ ...draft, text: 'Bonjour\u0007' })).toMatchObject({ ok: false })
    expect(checkPublicPage({ ...draft, text: 'Un\n\n\tDeux' }).ok).toBe(true)
  })

  it("n'accepte qu'un logo hébergé par Discord", () => {
    expect(checkPublicPage({ ...draft, logoUrl: 'https://cdn.discordapp.com/icons/1/a.png' }).ok).toBe(true)
    for (const bad of ['https://exemple.fr/a.png', 'http://cdn.discordapp.com/a.png', 'https://cdn.discordapp.com/']) {
      expect(checkPublicPage({ ...draft, logoUrl: bad })).toMatchObject({ ok: false })
    }
  })

  it('veut une invitation Discord pour « Postuler »', () => {
    expect(checkPublicPage({ ...draft, applyUrl: 'https://discord.com/invite/abc' }).ok).toBe(true)
    expect(checkPublicPage({ ...draft, applyUrl: 'https://evil.example/discord.gg/x' })).toStrictEqual({
      ok: false,
      error: 'Le lien « Postuler » doit être une invitation Discord (https://discord.gg/…).',
    })
  })
})

describe('paragraphs', () => {
  it('découpe le texte aux lignes vides', () => {
    expect(paragraphs('Un\nsuite\n\n\nDeux  \n')).toStrictEqual(['Un\nsuite', 'Deux'])
    expect(paragraphs(null)).toStrictEqual([])
  })
})

describe('previewOf', () => {
  it('montre la page comme le public la verra', () => {
    const settings = { ...draft, name: '', guildName: 'ROB RUN', guildIconUrl: 'icone', headcount: 12 }
    expect(previewOf(settings)).toStrictEqual({
      name: 'ROB RUN',
      logoUrl: 'icone',
      text: 'Bonjour',
      headcount: 12,
      applyUrl: 'https://discord.gg/robots',
    })
    expect(previewOf({ ...settings, showHeadcount: false, applyUrl: ' ', text: '' })).toMatchObject({
      headcount: null,
      applyUrl: null,
      text: null,
    })
  })
})
