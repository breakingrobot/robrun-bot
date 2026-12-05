// Nouvelle sanction : membre, nature, motif ; une note ne prévient jamais le membre.

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { SanctionView } from '@/api/types'
import { NewSanctionDialog } from '@/pages/sanctions/NewSanctionDialog'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const elodie = { id: '42', name: 'Elodie', avatarUrl: null }
const bruno = { id: '43', name: 'Bruno', avatarUrl: null }

const SAVED: SanctionView = {
  id: 's1',
  member: elodie,
  kind: 'avertissement',
  reason: 'Insultes en vocal',
  author: bruno,
  createdAt: '2026-12-05T20:00:00Z',
  notified: true,
  liftedAt: null,
  liftedBy: null,
  liftReason: null,
  canLift: true,
}

describe('nouvelle sanction', () => {
  it('avertit un membre et le prévient en message privé', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse(SAVED, 201))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<NewSanctionDialog guildId={TEST_GUILD.id} candidates={[bruno, elodie]} />)

    await user.click(screen.getByRole('button', { name: /Nouvelle sanction/u }))
    // Sans membre ni motif : rien n'est envoyé, les erreurs le disent.
    await user.click(screen.getByRole('button', { name: 'Enregistrer' }))
    expect(screen.getAllByRole('alert').map((alert) => alert.textContent)).toStrictEqual([
      'Choisissez un membre.',
      'Indiquez le motif.',
    ])
    expect(fetchMock).not.toHaveBeenCalled()

    await user.click(screen.getByRole('combobox'))
    await user.click(screen.getByRole('option', { name: 'Elodie' }))
    await user.type(screen.getByLabelText(/Motif, lu par le membre/u), '  Insultes en vocal ')
    await user.click(screen.getByRole('button', { name: 'Enregistrer' }))

    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/sanctions`)
    expect(init?.method).toBe('POST')
    expect(init?.body).toBe(
      JSON.stringify({ userId: '42', kind: 'avertissement', reason: 'Insultes en vocal', notify: true }),
    )
  })

  it('une note ne prévient jamais le membre', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ ...SAVED, kind: 'note', notified: null }, 201))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<NewSanctionDialog guildId={TEST_GUILD.id} candidates={[elodie]} initial={elodie} />)

    await user.click(screen.getByRole('button', { name: /Nouvelle sanction/u }))
    await user.click(screen.getByRole('radio', { name: 'Note' }))
    expect(screen.queryByLabelText(/Prévenir le membre/u)).not.toBeInTheDocument()
    await user.type(screen.getByLabelText(/Ce qu’il faut retenir/u), 'Absent sans prévenir')
    await user.click(screen.getByRole('button', { name: 'Enregistrer' }))

    const [, init] = fetchMock.mock.calls[0] ?? []
    expect(init?.body).toBe(
      JSON.stringify({ userId: '42', kind: 'note', reason: 'Absent sans prévenir', notify: false }),
    )
  })
})
