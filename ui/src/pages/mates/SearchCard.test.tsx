// Carte d'une recherche de mates : rejoindre en un clic, quitter, clôture réservée au lanceur et au staff.

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { MatesSearchView } from '@/api/types'
import { SearchCard } from '@/pages/mates/SearchCard'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const elodie = { id: '42', name: 'Elodie', avatarUrl: null }
const bruno = { id: '43', name: 'Bruno', avatarUrl: null }

const SEARCH: MatesSearchView = {
  id: 's1',
  activity: 'braquage',
  title: '💰 Braquage',
  size: 3,
  note: 'Banque, ramenez des perceuses',
  host: elodie,
  members: [elodie],
  status: 'ouverte',
  createdAt: '2026-12-05T20:00:00Z',
  expiresAt: '2026-12-05T21:00:00Z',
  filledAt: null,
  voiceChannelId: null,
  messageUrl: 'https://discord.com/channels/1/2/3',
  closedAt: null,
  closedBy: null,
  mine: false,
  canJoin: true,
  canLeave: false,
  canClose: false,
}

const NOW = Date.parse('2026-12-05T20:20:00Z')

describe('carte d’une recherche de mates', () => {
  it('montre l’activité, les places et le temps restant', () => {
    renderInGuild(<SearchCard guildId={TEST_GUILD.id} search={SEARCH} canAct sheets={undefined} now={NOW} />)
    expect(screen.getByRole('heading', { name: '💰 Braquage' })).toBeVisible()
    expect(screen.getByText('1/3')).toBeVisible()
    expect(screen.getByText('Banque, ramenez des perceuses')).toBeVisible()
    expect(screen.getByText(/2 places · fin dans 40 min/u)).toBeVisible()
    expect(screen.queryByRole('button', { name: /Clore/u })).not.toBeInTheDocument()
  })

  it('« Rejoindre » prend une place', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ ...SEARCH, mine: true, members: [elodie, bruno] }))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<SearchCard guildId={TEST_GUILD.id} search={SEARCH} canAct sheets={undefined} now={NOW} />)

    await user.click(screen.getByRole('button', { name: /Rejoindre/u }))

    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/mates/recherches/s1/place`)
    expect(init?.method).toBe('PUT')
  })

  it('un membre du groupe le quitte ; le lanceur clôt après confirmation', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse(SEARCH))
    vi.stubGlobal('fetch', fetchMock)
    const member = { ...SEARCH, members: [elodie, bruno], mine: true, canJoin: false, canLeave: true }
    const { unmount } = renderInGuild(
      <SearchCard guildId={TEST_GUILD.id} search={member} canAct sheets={undefined} now={NOW} />,
    )
    expect(screen.getByText('Vous en êtes')).toBeVisible()
    await user.click(screen.getByRole('button', { name: /Quitter/u }))
    expect(fetchMock.mock.calls[0]?.[1]?.method).toBe('DELETE')
    unmount()

    const host = { ...SEARCH, mine: true, canJoin: false, canClose: true }
    renderInGuild(<SearchCard guildId={TEST_GUILD.id} search={host} canAct sheets={undefined} now={NOW} />)
    await user.click(screen.getByRole('button', { name: /Clore/u }))
    await user.click(screen.getByRole('button', { name: 'Clore la recherche' }))
    const [url, init] = fetchMock.mock.calls[1] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/mates/recherches/s1/cloture`)
    expect(init?.method).toBe('POST')
  })

  it('un groupe complet donne son vocal ; hors du clan, on regarde seulement', () => {
    const formed = {
      ...SEARCH,
      status: 'complete' as const,
      members: [elodie, bruno, { id: '44', name: 'Chloé', avatarUrl: null }],
      filledAt: '2026-12-05T20:10:00Z',
      voiceChannelId: '900',
      canJoin: false,
      canClose: true,
    }
    renderInGuild(<SearchCard guildId={TEST_GUILD.id} search={formed} canAct={false} sheets={undefined} now={NOW} />)
    expect(screen.getByText(/Groupe complet/u)).toBeVisible()
    expect(screen.getByText('Vocal de groupe ouvert')).toBeVisible()
    expect(screen.queryByRole('button', { name: /Rejoindre|Clore/u })).not.toBeInTheDocument()
  })
})
