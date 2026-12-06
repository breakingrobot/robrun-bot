// Réglages de l'accueil : l'aperçu suit la saisie, la saisie est vérifiée avant l'envoi.

import { screen, within } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { WelcomeSettings } from '@/api/types'
import { WelcomeSettingsForm } from '@/pages/configuration/WelcomeSettingsForm'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const SETTINGS: WelcomeSettings = {
  channelId: '501',
  text: '',
  imageUrl: '',
  rulesChannelId: '502',
  applyChannelId: '',
  generalChannelId: '',
  leaveChannelId: '',
  leaveEnabled: true,
  defaultText: 'Ravi de te voir parmi nous !',
  guildName: 'ROB RUN',
  memberCount: 24,
  channels: [
    { id: '501', name: 'bienvenue' },
    { id: '502', name: 'reglement' },
  ],
  updatedAt: null,
  postProblems: [],
}

const VIEWER = { name: 'Elodie', avatarUrl: null }

describe('réglages de l’accueil', () => {
  it('dit quels droits manquent au bot, au-dessus du formulaire', () => {
    const problem =
      'Le bot ne peut pas publier le message de bienvenue dans #bienvenue : il lui manque « Envoyer des messages ».'
    const settings = { ...SETTINGS, postProblems: [problem] }
    renderInGuild(<WelcomeSettingsForm guildId={TEST_GUILD.id} settings={settings} viewer={VIEWER} />)
    expect(screen.getByRole('status', { name: 'Droits du bot' })).toHaveTextContent(problem)
  })

  it('montre le message tel que Discord l’affichera, et suit la saisie', async () => {
    const user = userEvent.setup()
    renderInGuild(<WelcomeSettingsForm guildId={TEST_GUILD.id} settings={SETTINGS} viewer={VIEWER} />)

    const welcome = screen.getByRole('article', { name: 'Aperçu du message de bienvenue' })
    expect(within(welcome).getByRole('heading', { name: '👋 Bienvenue Elodie !' })).toBeVisible()
    expect(within(welcome).getByText('#reglement')).toBeVisible()
    expect(within(welcome).getByText('Tu es le 24e membre 🎉')).toBeVisible()

    await user.type(screen.getByLabelText('Texte d’introduction'), 'Présente-toi !')
    expect(within(welcome).getByText('Présente-toi !')).toBeVisible()
    await user.click(screen.getByRole('switch', { name: 'Messages de départ' }))
    expect(screen.getByText('Aucun message de départ.')).toBeVisible()
  })

  it('enregistre la saisie', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse(SETTINGS))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<WelcomeSettingsForm guildId={TEST_GUILD.id} settings={SETTINGS} viewer={VIEWER} />)

    expect(screen.getByText('Dans #bienvenue, à chaque départ')).toBeVisible()
    await user.type(screen.getByLabelText('Texte d’introduction'), '  Présente-toi !  ')
    await user.click(screen.getByRole('switch', { name: 'Messages de départ' }))
    await user.click(screen.getByRole('button', { name: 'Enregistrer' }))
    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect([url, init?.method]).toStrictEqual([`/api/guilds/${TEST_GUILD.id}/config/accueil`, 'PUT'])
    expect(JSON.parse(String(init?.body))).toStrictEqual({
      channelId: '501',
      text: 'Présente-toi !',
      imageUrl: '',
      rulesChannelId: '502',
      applyChannelId: '',
      generalChannelId: '',
      leaveChannelId: '',
      leaveEnabled: false,
    })
  })

  it('refuse une image hors https sans rien envoyer', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>()
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<WelcomeSettingsForm guildId={TEST_GUILD.id} settings={SETTINGS} viewer={VIEWER} />)

    await user.type(screen.getByLabelText(/Image en grand/u), 'http://exemple.fr/a.png')
    await user.click(screen.getByRole('button', { name: 'Enregistrer' }))
    expect(screen.getByRole('alert')).toHaveTextContent('https://')
    expect(fetchMock).not.toHaveBeenCalled()
  })

  it('signale un salon réglé puis supprimé', () => {
    renderInGuild(
      <WelcomeSettingsForm guildId={TEST_GUILD.id} settings={{ ...SETTINGS, rulesChannelId: '999' }} viewer={VIEWER} />,
    )
    expect(screen.getByRole('combobox', { name: 'Salon du règlement' })).toHaveTextContent('#salon supprimé')
  })
})
