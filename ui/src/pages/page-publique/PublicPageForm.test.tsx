// Éditeur de la page publique : saisie vérifiée avant l'envoi, publication en un enregistrement.

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { PublicPageSettings } from '@/api/types'
import { PublicPageForm } from '@/pages/page-publique/PublicPageForm'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const SETTINGS: PublicPageSettings = {
  enabled: false,
  name: '',
  logoUrl: '',
  text: '',
  showHeadcount: true,
  applyUrl: '',
  guildName: 'ROB RUN',
  guildIconUrl: null,
  headcount: 24,
  publicPath: `/clan/${TEST_GUILD.id}`,
  updatedAt: null,
  updatedBy: null,
}

describe('éditeur de la page publique', () => {
  it('publie la page rédigée, aperçu compris', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ ...SETTINGS, enabled: true }))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<PublicPageForm guildId={TEST_GUILD.id} settings={SETTINGS} canSave />)

    await user.type(screen.getByLabelText('Texte de présentation'), 'On recrute.')
    await user.type(screen.getByLabelText(/Lien « Postuler »/u), 'https://discord.gg/robots')
    await user.click(screen.getByRole('switch', { name: 'Publier la page' }))
    // L'aperçu suit la saisie : nom du serveur par défaut, effectif, bouton.
    expect(screen.getByRole('heading', { name: 'ROB RUN', level: 2 })).toBeVisible()
    expect(screen.getByText('24 membres')).toBeVisible()
    expect(screen.getByRole('link', { name: /Postuler/u })).toHaveAttribute('href', 'https://discord.gg/robots')

    await user.click(screen.getByRole('button', { name: 'Enregistrer' }))
    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect([url, init?.method]).toStrictEqual([`/api/guilds/${TEST_GUILD.id}/page-publique`, 'PUT'])
    expect(JSON.parse(String(init?.body))).toStrictEqual({
      enabled: true,
      name: '',
      logoUrl: '',
      text: 'On recrute.',
      showHeadcount: true,
      applyUrl: 'https://discord.gg/robots',
    })
  })

  it('refuse un logo hors de Discord sans rien envoyer', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>()
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<PublicPageForm guildId={TEST_GUILD.id} settings={SETTINGS} canSave />)

    await user.type(screen.getByLabelText(/Logo/u), 'https://exemple.fr/logo.png')
    await user.click(screen.getByRole('button', { name: 'Enregistrer' }))
    expect(screen.getByRole('alert')).toHaveTextContent('hébergée par Discord')
    expect(fetchMock).not.toHaveBeenCalled()
  })

  it('hors du clan, rien ne s’enregistre au nom de l’admin', () => {
    renderInGuild(<PublicPageForm guildId={TEST_GUILD.id} settings={SETTINGS} canSave={false} />)
    expect(screen.getByRole('button', { name: 'Enregistrer' })).toBeDisabled()
    expect(screen.getByText(/rôle membre du clan/u)).toBeVisible()
  })
})
