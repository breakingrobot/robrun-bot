// Carte d'une sanction : levée avec motif facultatif, bouton absent sans droit.

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { SanctionView } from '@/api/types'
import { SanctionCard } from '@/pages/sanctions/SanctionCard'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const SANCTION: SanctionView = {
  id: 's1',
  member: { id: '42', name: 'Elodie', avatarUrl: null },
  kind: 'avertissement',
  reason: 'Insultes en vocal',
  author: { id: '46', name: 'Marc', avatarUrl: null },
  createdAt: '2026-12-05T20:00:00Z',
  notified: false,
  liftedAt: null,
  liftedBy: null,
  liftReason: null,
  canLift: true,
}

describe('carte d’une sanction', () => {
  it('se lève avec un motif', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ ...SANCTION, liftedAt: SANCTION.createdAt }))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(
      <ul>
        <SanctionCard guildId={TEST_GUILD.id} sanction={SANCTION} sheets={undefined} />
      </ul>,
    )
    expect(screen.getByText(/Message privé refusé/u)).toBeVisible()

    await user.click(screen.getByRole('button', { name: /Lever/u }))
    await user.type(screen.getByLabelText(/Pourquoi/u), ' Erreur de personne ')
    await user.click(screen.getByRole('button', { name: 'Lever la sanction' }))

    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/sanctions/s1/levee`)
    expect(init?.body).toBe(JSON.stringify({ reason: 'Erreur de personne' }))
  })

  it('levée : barrée, sans bouton, avec qui l’a levée', () => {
    const lifted = {
      ...SANCTION,
      canLift: false,
      liftedAt: '2026-12-06T10:00:00Z',
      liftedBy: { id: '45', name: 'Lina', avatarUrl: null },
      liftReason: 'Malentendu',
    }
    renderInGuild(
      <ul>
        <SanctionCard guildId={TEST_GUILD.id} sanction={lifted} sheets={undefined} />
      </ul>,
    )
    expect(screen.queryByRole('button', { name: /Lever/u })).not.toBeInTheDocument()
    expect(screen.getByText(/par Lina : Malentendu/u)).toBeVisible()
  })
})
