// Mes absences : liste, déclaration d'une période, retrait.

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { Absence } from '@/api/types'
import { AbsencesSection } from '@/pages/ops/AbsencesSection'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const ABSENCE: Absence = {
  id: 'a1',
  member: { id: '42', name: 'Elodie', avatarUrl: null },
  startsOn: '2026-12-24',
  endsOn: '2027-01-02',
  reason: 'Vacances',
}

const BASE = `/api/guilds/${TEST_GUILD.id}/absences`

/** `fetch` simulé : la liste en GET, la création et le retrait en écriture. */
const stubApi = () => {
  const fetchMock = vi.fn<typeof fetch>((_url, init) => {
    if (init?.method === 'POST') return jsonResponse({ absence: ABSENCE, applied: 2 }, 201)
    if (init?.method === 'DELETE') return Promise.resolve(new Response(null, { status: 204 }))
    return jsonResponse({ items: [ABSENCE] })
  })
  vi.stubGlobal('fetch', fetchMock)
  return fetchMock
}

const writes = (fetchMock: ReturnType<typeof stubApi>) =>
  fetchMock.mock.calls.filter(([, init]) => init?.method && init.method !== 'GET')

describe('mes absences', () => {
  it('liste les absences avec leur motif', async () => {
    stubApi()
    renderInGuild(<AbsencesSection guildId={TEST_GUILD.id} />)
    expect(await screen.findByText(/Absent du 24 déc.+2027/u)).toBeVisible()
    expect(screen.getByText('· Vacances')).toBeVisible()
  })

  it('déclare une période avec son motif', async () => {
    const user = userEvent.setup()
    const fetchMock = stubApi()
    renderInGuild(<AbsencesSection guildId={TEST_GUILD.id} />)

    await user.clear(screen.getByLabelText('Premier jour'))
    await user.type(screen.getByLabelText('Premier jour'), '2026-12-24')
    await user.type(screen.getByLabelText('Dernier jour'), '2027-01-02')
    await user.type(screen.getByLabelText('Motif (facultatif)'), ' Vacances ')
    await user.click(screen.getByRole('button', { name: /Déclarer/u }))

    const [[url, init] = []] = writes(fetchMock)
    expect(url).toBe(BASE)
    expect(JSON.parse(String(init?.body))).toStrictEqual({
      startsOn: '2026-12-24',
      endsOn: '2027-01-02',
      reason: 'Vacances',
    })
  })

  it('refuse une période à l’envers sans rien envoyer', async () => {
    const user = userEvent.setup()
    const fetchMock = stubApi()
    renderInGuild(<AbsencesSection guildId={TEST_GUILD.id} />)

    await user.clear(screen.getByLabelText('Premier jour'))
    await user.type(screen.getByLabelText('Premier jour'), '2026-12-24')
    await user.type(screen.getByLabelText('Dernier jour'), '2026-12-20')
    await user.click(screen.getByRole('button', { name: /Déclarer/u }))

    expect(screen.getByText('Le dernier jour est avant le premier.')).toBeVisible()
    expect(writes(fetchMock)).toHaveLength(0)
  })

  it('retire une absence', async () => {
    const user = userEvent.setup()
    const fetchMock = stubApi()
    renderInGuild(<AbsencesSection guildId={TEST_GUILD.id} />)

    await user.click(await screen.findByRole('button', { name: /Retirer l’absence du 24 déc/u }))

    const [[url, init] = []] = writes(fetchMock)
    expect(url).toBe(`${BASE}/a1`)
    expect(init?.method).toBe('DELETE')
  })
})
