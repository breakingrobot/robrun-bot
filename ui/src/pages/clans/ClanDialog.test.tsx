// Ajouter un clan : saisie vérifiée comme le bot, statut proposé aux seuls Leads.

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import { ClanDialog } from '@/pages/clans/ClanDialog'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const SAVED = {
  id: 'c1',
  name: 'Les Krakens',
  tag: 'KRA',
  status: 'hostile',
  statusChangedAt: '2026-12-05T20:00:00Z',
  createdBy: { id: '45', name: 'Lina', avatarUrl: null },
  createdAt: '2026-12-05T20:00:00Z',
  updatedBy: { id: '45', name: 'Lina', avatarUrl: null },
  updatedAt: '2026-12-05T20:00:00Z',
}

describe('ajout d’un clan', () => {
  it('envoie le nom, le tag sans crochets et le statut choisi par un Lead', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse(SAVED, 201))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<ClanDialog guildId={TEST_GUILD.id} canSetStatus />)
    await user.click(screen.getByRole('button', { name: /Ajouter un clan/u }))
    await user.type(screen.getByLabelText('Nom'), '  Les Krakens ')
    // « [[ » : crochet littéral pour user-event.
    await user.type(screen.getByLabelText('Tag (facultatif)'), '[[KRA]')
    await user.click(screen.getByRole('radio', { name: 'Hostile' }))
    await user.click(screen.getByRole('button', { name: 'Ajouter' }))

    expect(fetchMock).toHaveBeenCalledOnce()
    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/clans`)
    expect(init?.method).toBe('POST')
    expect(JSON.parse(String(init?.body))).toStrictEqual({ name: 'Les Krakens', tag: 'KRA', status: 'hostile' })
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })

  it('refuse un tag invalide sans rien envoyer, et ne propose pas le statut à un Lieutenant', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>()
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<ClanDialog guildId={TEST_GUILD.id} canSetStatus={false} />)
    await user.click(screen.getByRole('button', { name: /Ajouter un clan/u }))
    expect(screen.queryByRole('radio', { name: 'Hostile' })).not.toBeInTheDocument()
    await user.type(screen.getByLabelText('Nom'), 'Zoo')
    await user.type(screen.getByLabelText('Tag (facultatif)'), 'K')
    await user.click(screen.getByRole('button', { name: 'Ajouter' }))
    expect(screen.getByRole('alert')).toHaveTextContent('Le tag tient en 2 à 8 lettres ou chiffres')
    expect(fetchMock).not.toHaveBeenCalled()
  })
})
