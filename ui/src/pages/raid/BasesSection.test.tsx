// Bases du cycle : alerte confirmée avant d'appeler les défenseurs, base de son équipe à déclarer.

import { screen, within } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { RaidBoard } from '@/api/types'
import { BasesSection } from '@/pages/raid/BasesSection'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const elodie = { id: '42', name: 'Elodie', avatarUrl: null }
const ROCK = { id: 'd1', name: 'Fall Rock', tier: 2, label: 'Fall Rock T2' }
const DISTRICTS = { districts: [{ ...ROCK, bases: 1, cibles: 0 }], canManage: false }

const BOARD: RaidBoard = {
  bases: [
    {
      id: 'b1',
      teamId: 't1',
      teamName: 'Alpha',
      district: ROCK,
      colony: 12,
      label: 'Fall Rock T2 · colonie 12',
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

  it('déclarer la base d’une équipe : district connu sans niveau, nouveau district avec son niveau', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>((url) =>
      String(url).endsWith('/raid/districts')
        ? jsonResponse(DISTRICTS)
        : jsonResponse({ ...BOARD.bases[0], teamName: 'Bravo' }),
    )
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<BasesSection guildId={TEST_GUILD.id} board={BOARD} canAct now={NOW} />)
    const saves = () => fetchMock.mock.calls.filter(([, init]) => init?.method === 'PUT')

    await user.click(screen.getByRole('button', { name: 'Déclarer la base de Bravo' }))
    const dialog = screen.getByRole('dialog')
    expect(within(dialog).queryByLabelText('Terrain')).not.toBeInTheDocument()
    await user.type(within(dialog).getByLabelText('District'), 'Exemple Nord')
    await user.type(within(dialog).getByLabelText('Colonie'), '4')
    await user.click(within(dialog).getByRole('button', { name: 'Enregistrer' }))
    expect(within(dialog).getByRole('alert')).toHaveTextContent('« Exemple Nord » est un nouveau district')
    expect(saves()).toHaveLength(0)

    await user.click(within(dialog).getByRole('radio', { name: 'T1' }))
    await user.click(within(dialog).getByRole('button', { name: 'Enregistrer' }))
    const [url, init] = saves()[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/raid/bases/t2`)
    expect(init?.body).toBe(JSON.stringify({ district: 'Exemple Nord', tier: 1, colony: 4 }))
  })

  it('liste des districts indisponible : le site n’exige pas le niveau, le serveur tranche', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>((url) =>
      String(url).endsWith('/raid/districts')
        ? jsonResponse({ error: 'Indisponible.' }, 500)
        : jsonResponse(BOARD.bases[0]),
    )
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<BasesSection guildId={TEST_GUILD.id} board={BOARD} canAct now={NOW} />)

    await user.click(screen.getByRole('button', { name: 'Déclarer la base de Bravo' }))
    const dialog = screen.getByRole('dialog')
    await user.type(within(dialog).getByLabelText('District'), 'Exemple Nord')
    await user.type(within(dialog).getByLabelText('Colonie'), '4')
    await user.click(within(dialog).getByRole('button', { name: 'Enregistrer' }))
    const [, init] = fetchMock.mock.calls.find(([, i]) => i?.method === 'PUT') ?? []
    expect(init?.body).toBe(JSON.stringify({ district: 'Exemple Nord', tier: null, colony: 4 }))
  })

  it('un district connu affiche son niveau sans le redemander', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>((url) =>
      String(url).endsWith('/raid/districts') ? jsonResponse(DISTRICTS) : jsonResponse(BOARD.bases[0]),
    )
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<BasesSection guildId={TEST_GUILD.id} board={BOARD} canAct now={NOW} />)

    await user.click(screen.getByRole('button', { name: 'Modifier' }))
    const dialog = screen.getByRole('dialog')
    expect(within(dialog).getByLabelText('District')).toHaveValue('Fall Rock')
    expect(await within(dialog).findByText('Niveau connu : T2.')).toBeVisible()
    await user.clear(within(dialog).getByLabelText('Colonie'))
    await user.type(within(dialog).getByLabelText('Colonie'), '5')
    await user.click(within(dialog).getByRole('button', { name: 'Enregistrer' }))
    const [, init] = fetchMock.mock.calls.find(([, i]) => i?.method === 'PUT') ?? []
    expect(init?.body).toBe(JSON.stringify({ district: 'Fall Rock', tier: null, colony: 5 }))
  })

  it('hors du clan, ni alerte ni déclaration', () => {
    renderInGuild(<BasesSection guildId={TEST_GUILD.id} board={BOARD} canAct={false} now={NOW} />)
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
  })
})
