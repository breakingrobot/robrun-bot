// Bases du cycle : alerte confirmée avant d'appeler les défenseurs, base de son équipe à déclarer.

import { screen, within } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { RaidBoard } from '@/api/types'
import { BasesSection } from '@/pages/raid/BasesSection'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const elodie = { id: '42', name: 'Elodie', avatarUrl: null }

const BOARD: RaidBoard = {
  bases: [
    {
      id: 'b1',
      teamId: 't1',
      teamName: 'Alpha',
      district: 3,
      colony: 12,
      plot: '7B',
      label: 'District 3 · colonie 12 · terrain 7B',
      updatedBy: elodie,
      updatedAt: '2026-12-05T18:00:00Z',
    },
  ],
  open: [],
  history: [],
  myBaseIds: ['b1'],
  teams: [
    { id: 't1', name: 'Alpha' },
    { id: 't2', name: 'Bravo' },
  ],
  canManage: true,
  defense: false,
  limits: { baseCooldownMinutes: 5, hourlyLimit: 3 },
}

const NOW = Date.parse('2026-12-05T20:00:00Z')

describe('bases du cycle', () => {
  it('alerter demande confirmation puis lance l’alerte', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ id: 'a1', teamName: 'Alpha' }, 201))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<BasesSection guildId={TEST_GUILD.id} board={BOARD} canAct now={NOW} />)
    expect(screen.getByText('Votre équipe')).toBeVisible()

    await user.click(screen.getByRole('button', { name: /Alerter/u }))
    expect(fetchMock).not.toHaveBeenCalled()
    await user.click(screen.getByRole('button', { name: 'Oui, alerter' }))

    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/raid/alertes`)
    expect(init?.body).toBe(JSON.stringify({ baseId: 'b1' }))
  })

  it('une base déjà en alerte ne se réalerte pas', () => {
    const alerted = { ...BOARD, open: [{ baseId: 'b1' } as RaidBoard['open'][number]] }
    renderInGuild(<BasesSection guildId={TEST_GUILD.id} board={alerted} canAct now={NOW} />)
    expect(screen.getByText('Alerte en cours')).toBeVisible()
    expect(screen.queryByRole('button', { name: /Alerter/u })).not.toBeInTheDocument()
  })

  it('déclarer la base d’une équipe vérifie l’emplacement avant l’envoi', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ ...BOARD.bases[0], teamName: 'Bravo' }))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<BasesSection guildId={TEST_GUILD.id} board={BOARD} canAct now={NOW} />)

    await user.click(screen.getByRole('button', { name: 'Déclarer la base de Bravo' }))
    const dialog = screen.getByRole('dialog')
    await user.type(within(dialog).getByLabelText('District'), '12')
    await user.type(within(dialog).getByLabelText('Colonie'), '4')
    await user.type(within(dialog).getByLabelText('Terrain'), '9')
    await user.click(within(dialog).getByRole('button', { name: 'Enregistrer' }))
    expect(within(dialog).getByRole('alert')).toHaveTextContent('Le district va de 1 à 10.')
    expect(fetchMock).not.toHaveBeenCalled()

    await user.clear(within(dialog).getByLabelText('District'))
    await user.type(within(dialog).getByLabelText('District'), '2')
    await user.click(within(dialog).getByRole('button', { name: 'Enregistrer' }))
    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/raid/bases/t2`)
    expect(init?.body).toBe(JSON.stringify({ district: 2, colony: 4, plot: '9' }))
  })

  it('hors du clan, ni alerte ni déclaration', () => {
    renderInGuild(<BasesSection guildId={TEST_GUILD.id} board={BOARD} canAct={false} now={NOW} />)
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
  })
})
