import { describe, expect, it } from 'vitest'

import type { WelcomeSettings } from '@/api/types'
import { checkWelcome, ordinal, savedWelcomeMessage, TEXT_MAX, welcomePreview } from '@/lib/reglages-accueil'

const settings: WelcomeSettings = {
  channelId: '501',
  text: '',
  imageUrl: '',
  rulesChannelId: '502',
  applyChannelId: '',
  generalChannelId: '504',
  leaveChannelId: '',
  leaveEnabled: true,
  defaultText: 'Ravi de te voir parmi nous !',
  guildName: 'Les Robots',
  memberCount: 12,
  channels: [
    { id: '501', name: 'bienvenue' },
    { id: '502', name: 'reglement' },
    { id: '504', name: 'general' },
    { id: '505', name: 'departs' },
  ],
  updatedAt: null,
  postProblems: [],
}

describe('ordinal', () => {
  it('écrit le rang comme le bot', () => {
    expect([ordinal(1), ordinal(2), ordinal(12)]).toStrictEqual(['1er', '2e', '12e'])
  })
})

describe('welcomePreview', () => {
  it('reprend le message du bot : titre, texte par défaut, salons cités, rang', () => {
    expect(welcomePreview(settings, 'Elodie')).toStrictEqual({
      channel: '#bienvenue',
      title: '👋 Bienvenue Elodie !',
      greeting: '@Elodie, bienvenue sur Les Robots !',
      text: 'Ravi de te voir parmi nous !',
      links: [
        { label: '📜 Règlement', channel: '#reglement' },
        { label: '💬 Discussion', channel: '#general' },
      ],
      rank: 'Tu es le 12e membre 🎉',
      image: null,
      footer: 'Les Robots · Membre n°12',
      goodbye: { text: '👋 Elodie a quitté le serveur.', channel: '#bienvenue' },
    })
  })

  it('suit la saisie : texte, salon des départs ou départs coupés', () => {
    const custom = welcomePreview({ ...settings, text: '  Présente-toi !  ', leaveChannelId: '505' }, 'Elodie')
    expect([custom.text, custom.goodbye?.channel]).toStrictEqual(['Présente-toi !', '#departs'])
    expect(welcomePreview({ ...settings, leaveEnabled: false }, 'Elodie').goodbye).toBeNull()
    expect(welcomePreview({ ...settings, channelId: '' }, 'Elodie').channel).toBeNull()
    expect(welcomePreview({ ...settings, memberCount: null }, 'Elodie').rank).toBeNull()
  })

  it('n’affiche que les images hébergées par Discord (politique de sécurité du site)', () => {
    const discord = 'https://cdn.discordapp.com/attachments/1/2/a.png'
    expect(welcomePreview({ ...settings, imageUrl: discord }, 'Elodie').image).toStrictEqual({
      url: discord,
      shown: true,
    })
    // Hors de Discord : envoyée par le bot, mais le site ne la charge pas.
    expect(welcomePreview({ ...settings, imageUrl: 'https://exemple.fr/a.gif' }, 'Elodie').image).toStrictEqual({
      url: 'https://exemple.fr/a.gif',
      shown: false,
    })
  })
})

describe('checkWelcome', () => {
  it('garde une saisie valable, sans espaces autour', () => {
    const checked = checkWelcome({ ...settings, text: '  Salut  ', imageUrl: ' https://exemple.fr/a.png ' })
    expect(checked).toMatchObject({ ok: true, value: { text: 'Salut', imageUrl: 'https://exemple.fr/a.png' } })
  })

  it('refuse un texte trop long ou invisible et une image hors https, comme le bot', () => {
    expect(checkWelcome({ ...settings, text: 'é'.repeat(TEXT_MAX) }).ok).toBe(true)
    expect(checkWelcome({ ...settings, text: 'x'.repeat(TEXT_MAX + 1) })).toMatchObject({ ok: false })
    expect(checkWelcome({ ...settings, text: 'Salut‮' })).toMatchObject({ ok: false })
    for (const bad of [
      'http://exemple.fr/a.png',
      'ftp://exemple.fr/a.png',
      'https://',
      'https:///a.png',
      'https://a b.png',
    ]) {
      expect(checkWelcome({ ...settings, imageUrl: bad })).toMatchObject({ ok: false })
    }
  })
})

describe('enregistrement des réglages de l’accueil', () => {
  it('avertit quand le bot ne pourra pas publier, sans refuser les réglages', () => {
    expect(savedWelcomeMessage(settings)).toBe('Réglages de l’accueil enregistrés.')
    const problem =
      'Le bot ne peut pas publier le message de bienvenue dans #bienvenue : il lui manque « Envoyer des messages ».'
    expect(savedWelcomeMessage({ ...settings, postProblems: [problem] })).toStrictEqual({
      warning: `Réglages de l’accueil enregistrés, mais : ${problem}`,
    })
  })
})
