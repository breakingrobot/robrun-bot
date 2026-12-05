// Carte d'une alerte en cours : « J'arrive » en un clic, clôture réservée au lanceur, aux défenseurs et au staff.

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { RaidAlertView } from '@/api/types'
import { AlertCard } from '@/pages/raid/AlertCard'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const bruno = { id: '43', name: 'Bruno', avatarUrl: null }
const chloe = { id: '44', name: 'Chloé', avatarUrl: null }

const ALERT: RaidAlertView = {
  id: 'a1',
  baseId: 'b1',
  teamName: 'Alpha',
  baseLabel: 'District 3 · colonie 12 · terrain 7B',
  raisedBy: chloe,
  raisedAt: '2026-12-05T20:00:00Z',
  warnedCount: 2,
  escalatedAt: null,
  voiceChannelId: '900',
  messageUrl: 'https://discord.com/channels/1/2/3',
  responders: [],
  mine: false,
  canClose: false,
  closedAt: null,
  closedBy: null,
  outcome: null,
  attacker: null,
}

const NOW = Date.parse('2026-12-05T20:00:20Z')

describe('carte d’une alerte raid', () => {
  it('compte la minute avant l’appel au rôle Défense', () => {
    renderInGuild(<AlertCard guildId={TEST_GUILD.id} alert={ALERT} canAct sheets={undefined} now={NOW} />)
    expect(screen.getByRole('heading', { name: 'Raid sur la base « Alpha »' })).toBeVisible()
    expect(screen.getByText(/2 défenseurs en jeu prévenus · appel au rôle Défense dans 40 s/u)).toBeVisible()
    expect(screen.getByText('Vocal de défense ouvert')).toBeVisible()
    expect(screen.queryByRole('button', { name: /Clore/u })).not.toBeInTheDocument()
  })

  it('« J’arrive » envoie la réponse', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ ...ALERT, mine: true, responders: [bruno] }))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<AlertCard guildId={TEST_GUILD.id} alert={ALERT} canAct sheets={undefined} now={NOW} />)

    await user.click(screen.getByRole('button', { name: 'J’arrive' }))

    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/raid/alertes/a1/arrive`)
    expect(init?.method).toBe('PUT')
  })

  it('un défenseur clôt avec l’issue et le clan attaquant', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ ...ALERT, closedAt: ALERT.raisedAt }))
    vi.stubGlobal('fetch', fetchMock)
    const mine = { ...ALERT, mine: true, canClose: true, responders: [bruno] }
    renderInGuild(<AlertCard guildId={TEST_GUILD.id} alert={mine} canAct sheets={undefined} now={NOW} />)
    expect(screen.queryByRole('button', { name: 'J’arrive' })).not.toBeInTheDocument()
    expect(screen.getByText('Des défenseurs arrivent : pas d’appel au rôle.', { exact: false })).toBeVisible()

    await user.click(screen.getByRole('button', { name: /Clore/u }))
    await user.click(screen.getByRole('radio', { name: 'Base raidée' }))
    await user.type(screen.getByLabelText(/Clan attaquant/u), ' KRA ')
    await user.click(screen.getByRole('button', { name: 'Clore l’alerte' }))

    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/raid/alertes/a1/cloture`)
    expect(init?.method).toBe('POST')
    expect(init?.body).toBe(JSON.stringify({ outcome: 'raidee', attacker: 'KRA' }))
  })

  it('hors du clan, on regarde sans répondre ni clore', () => {
    const closable = { ...ALERT, canClose: true }
    renderInGuild(<AlertCard guildId={TEST_GUILD.id} alert={closable} canAct={false} sheets={undefined} now={NOW} />)
    expect(screen.queryByRole('button', { name: 'J’arrive' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Clore/u })).not.toBeInTheDocument()
  })
})
