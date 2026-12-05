// Formulaire « Publier une annonce » : aperçu, contrôle avant envoi, requête JSON ; rien sans salon où le bot écrit.

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { StaffAnnonceView } from '@/api/types'
import { PublishStaffForm } from '@/pages/annonces/PublishStaffForm'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const CHANNELS = [
  { id: '500', name: 'annonces' },
  { id: '501', name: 'staff' },
]
const ROLES = [{ id: '300', name: 'Lead', color: null }]

const PUBLISHED: StaffAnnonceView = {
  id: 's1',
  title: 'Op ce soir',
  bodyHtml: '<p>Rendez-vous à 21 h.</p>',
  color: 0xed_42_45,
  imageUrl: null,
  mention: null,
  channelId: '500',
  channelName: 'annonces',
  messageUrl: 'https://discord.com/channels/1/500/900',
  author: { id: '46', name: 'Marc', avatarUrl: null },
  postedAt: '2026-12-05T18:00:00Z',
}

describe('formulaire « Publier une annonce »', () => {
  it('montre l’aperçu et publie sans mention par défaut', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse(PUBLISHED, 201))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<PublishStaffForm guildId={TEST_GUILD.id} channels={CHANNELS} roles={ROLES} />)

    await user.type(screen.getByLabelText(/^Titre/u), '  Op ce soir ')
    await user.type(screen.getByLabelText(/^Texte/u), 'Rendez-vous à 21 h.')
    await user.click(screen.getByRole('button', { name: 'Rouge' }))
    const preview = screen.getByRole('region', { name: 'Aperçu' })
    expect(preview).toHaveTextContent('Op ce soir')
    expect(preview).toHaveTextContent('Rendez-vous à 21 h.')
    expect(preview).toHaveTextContent('Personne n’est notifié')
    await user.click(screen.getByRole('button', { name: 'Publier l’annonce' }))

    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect([url, init?.method]).toStrictEqual([`/api/guilds/${TEST_GUILD.id}/annonces/publier`, 'POST'])
    expect(JSON.parse(String(init?.body))).toStrictEqual({
      channelId: '500',
      title: 'Op ce soir',
      text: 'Rendez-vous à 21 h.',
      color: 'rouge',
      imageUrl: '',
      mention: 'aucune',
      roleId: null,
    })
  })

  it('dit quoi corriger sans rien envoyer', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse(PUBLISHED, 201))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<PublishStaffForm guildId={TEST_GUILD.id} channels={CHANNELS} roles={ROLES} />)

    await user.type(screen.getByLabelText(/^Image/u), 'http://exemple.fr/a.png')
    await user.type(screen.getByLabelText(/Code couleur/u), 'fuchsia')
    await user.click(screen.getByRole('button', { name: 'Publier l’annonce' }))

    expect(screen.getByText('Le titre est obligatoire.')).toBeVisible()
    expect(screen.getByText('Le texte est obligatoire.')).toBeVisible()
    expect(screen.getByText(/Couleur inconnue/u)).toBeVisible()
    expect(screen.getByText(/commence par https:\/\//u)).toBeVisible()
    expect(fetchMock).not.toHaveBeenCalled()
  })

  it('sans salon où le bot peut écrire, dit quoi faire', () => {
    renderInGuild(<PublishStaffForm guildId={TEST_GUILD.id} channels={[]} roles={ROLES} />)
    expect(screen.getByText(/Le bot ne peut écrire dans aucun salon/u)).toBeVisible()
    expect(screen.getByRole('button', { name: 'Publier l’annonce' })).toBeDisabled()
  })
})
