// Déclaration des années de prison : contrôle avant envoi, cycle fermé, correction par le staff.

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { StatsJail } from '@/api/types'
import { JailForm } from '@/pages/classements/JailForm'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const OPEN: StatsJail = { cycleId: 'c1', years: null, open: true }

describe('années de prison', () => {
  it('déclare les années du cycle', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ cycleId: 'c1', userId: '1', years: 40 }))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<JailForm guildId={TEST_GUILD.id} jail={OPEN} canManage={false} clanMembers={[]} />)

    await user.type(screen.getByLabelText('Années de prison'), '40')
    await user.click(screen.getByRole('button', { name: 'Déclarer' }))

    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/stats/prison`)
    expect(init?.method).toBe('PUT')
    expect(init?.body).toBe(JSON.stringify({ cycleId: 'c1', years: 40 }))
  })

  it('refuse plus de 40 ans sans rien envoyer', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>()
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<JailForm guildId={TEST_GUILD.id} jail={OPEN} canManage={false} clanMembers={[]} />)

    await user.type(screen.getByLabelText('Années de prison'), '41')
    await user.click(screen.getByRole('button', { name: 'Déclarer' }))

    expect(screen.getByText(/entre 0 et 40 ans/u)).toBeVisible()
    expect(fetchMock).not.toHaveBeenCalled()
  })

  it('un cycle clos depuis plus de 48 h ne se déclare plus', () => {
    const closed = { ...OPEN, years: 12, open: false }
    renderInGuild(<JailForm guildId={TEST_GUILD.id} jail={closed} canManage={false} clanMembers={[]} />)
    expect(screen.queryByRole('button', { name: 'Déclarer' })).toBeNull()
    expect(screen.getByText(/12 ans déclarés/u)).toBeVisible()
  })

  it('le staff corrige la déclaration d’un membre', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ cycleId: 'c1', userId: '43', years: 5 }))
    vi.stubGlobal('fetch', fetchMock)
    const bruno = { id: '43', name: 'Bruno', avatarUrl: null }
    renderInGuild(<JailForm guildId={TEST_GUILD.id} jail={OPEN} canManage clanMembers={[bruno]} />)

    await user.click(screen.getByRole('combobox'))
    await user.click(screen.getByRole('option', { name: /Bruno/u }))
    await user.type(screen.getByLabelText('Années de prison'), '5')
    await user.click(screen.getByRole('button', { name: 'Déclarer' }))

    const [, init] = fetchMock.mock.calls[0] ?? []
    expect(init?.body).toBe(JSON.stringify({ cycleId: 'c1', years: 5, userId: '43' }))
  })
})
