// Carte d'une cible de la galerie : intérêt en un clic (bascule), lecture seule une fois close au wipe.

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { CibleView } from '@/api/types'
import { CibleCard } from '@/pages/cibles/CibleCard'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const elodie = { id: '42', name: 'Elodie', avatarUrl: null }

const CIBLE: CibleView = {
  id: 'c1',
  name: 'Entrepôt',
  district: { id: 'd1', name: 'Fall Rock', tier: 2, label: 'Fall Rock T2' },
  colony: 12,
  clan: '[KRA]',
  notes: null,
  label: 'Fall Rock T2 · colonie 12',
  status: 'reperee',
  serverId: 'EU-0 1810',
  captures: [1, 2],
  votes: 2,
  mine: false,
  opId: null,
  threadUrl: null,
  createdBy: elodie,
  createdAt: '2026-12-02T10:00:00Z',
  updatedBy: elodie,
  updatedAt: '2026-12-02T10:00:00Z',
  closedAt: null,
  canEdit: false,
}

describe('carte d’une cible de raid', () => {
  it('montre la première capture, l’emplacement, le statut et le clan', () => {
    renderInGuild(<CibleCard guildId={TEST_GUILD.id} cible={CIBLE} canAct onOpen={() => {}} />)
    expect(screen.getByRole('heading', { name: 'Entrepôt' })).toBeVisible()
    expect(screen.getByRole('img', { name: 'Capture 1 de Entrepôt' })).toHaveAttribute(
      'src',
      `/api/guilds/${TEST_GUILD.id}/cibles/c1/captures/1`,
    )
    expect(screen.getByText('Fall Rock T2 · colonie 12')).toBeVisible()
    expect(screen.getByText('Repérée')).toBeVisible()
    expect(screen.getByText('[KRA]', { exact: false })).toBeVisible()
  })

  it('« Intéressé » ajoute l’intérêt', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ ...CIBLE, mine: true, votes: 3 }))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<CibleCard guildId={TEST_GUILD.id} cible={CIBLE} canAct onOpen={() => {}} />)

    const button = screen.getByRole('button', { name: /Intéressé · 2/u })
    expect(button).toHaveAttribute('aria-pressed', 'false')
    await user.click(button)
    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/cibles/c1/interet`)
    expect(init?.body).toBe(JSON.stringify({ interested: true }))
    expect(init?.method).toBe('PUT')
  })

  it('un second clic retire l’intérêt', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ ...CIBLE, mine: false, votes: 2 }))
    vi.stubGlobal('fetch', fetchMock)
    const mine = { ...CIBLE, mine: true, votes: 3 }
    renderInGuild(<CibleCard guildId={TEST_GUILD.id} cible={mine} canAct onOpen={() => {}} />)
    const button = screen.getByRole('button', { name: /Intéressé · 3/u })
    expect(button).toHaveAttribute('aria-pressed', 'true')
    await user.click(button)
    expect(fetchMock.mock.calls[0]?.[1]?.body).toBe(JSON.stringify({ interested: false }))
  })

  it('close au wipe ou hors du clan : on regarde sans voter', () => {
    const wiped = { ...CIBLE, closedAt: '2026-12-08T17:00:00Z' }
    renderInGuild(<CibleCard guildId={TEST_GUILD.id} cible={wiped} canAct onOpen={() => {}} />)
    expect(screen.getByText('Close au wipe')).toBeVisible()
    expect(screen.queryByRole('button', { name: /Intéressé/u })).not.toBeInTheDocument()
  })

  it('« Voir la fiche » ouvre le détail', async () => {
    const user = userEvent.setup()
    const onOpen = vi.fn<(cibleId: string) => void>()
    renderInGuild(<CibleCard guildId={TEST_GUILD.id} cible={CIBLE} canAct={false} onOpen={onOpen} />)
    expect(screen.queryByRole('button', { name: /Intéressé/u })).not.toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Voir la fiche de Entrepôt' }))
    expect(onOpen).toHaveBeenCalledWith('c1')
  })
})
