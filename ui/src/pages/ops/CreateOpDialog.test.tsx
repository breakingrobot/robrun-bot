// « Nouvelle op » : pré-remplissage avec le prochain combat, validation, envoi.

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { OpKindInfo, OpsBoard } from '@/api/types'
import { CreateOpDialog } from '@/pages/ops/CreateOpDialog'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const commerce: OpKindInfo = {
  kind: 'commerce',
  label: 'Conflit de commerce',
  emoji: '🏪',
  conflict: true,
  defaultSize: 3,
  sizes: [3, 6, 12],
  nextCombat: '2026-12-05T16:30:00Z',
}

const BOARD: Pick<OpsBoard, 'kinds' | 'maxSize' | 'cycles'> = { kinds: [commerce], maxSize: 30, cycles: [] }

const twoCycles = [
  { id: 'c1', label: 'EU-0 1810 · Burning Peak' },
  { id: 'c2', label: 'EU-0 1811 · Frozen Lake' },
]

describe('nouvelle op', () => {
  it('pré-remplit le prochain combat et envoie l’op', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ label: '🏪 Conflit de commerce' }, 201))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<CreateOpDialog guildId={TEST_GUILD.id} board={BOARD} />)

    await user.click(screen.getByRole('button', { name: /Nouvelle op/u }))
    expect(screen.getByLabelText('Heure du combat')).toHaveValue('17:30')
    await user.click(screen.getByRole('button', { name: 'Créer l’op' }))

    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/ops`)
    expect(JSON.parse(String(init?.body))).toStrictEqual({
      kind: 'commerce',
      title: null,
      date: '2026-12-05',
      time: '17:30',
      size: 3,
      cycleId: null,
    })
  })

  it('repart des valeurs du moment à chaque ouverture', async () => {
    const user = userEvent.setup()
    renderInGuild(<CreateOpDialog guildId={TEST_GUILD.id} board={BOARD} />)

    await user.click(screen.getByRole('button', { name: /Nouvelle op/u }))
    await user.clear(screen.getByLabelText('Heure du combat'))
    await user.type(screen.getByLabelText('Titre (facultatif)'), 'Port')
    await user.keyboard('{Escape}')
    await user.click(screen.getByRole('button', { name: /Nouvelle op/u }))

    expect(screen.getByLabelText('Heure du combat')).toHaveValue('17:30')
    expect(screen.getByLabelText('Titre (facultatif)')).toHaveValue('')
  })

  it('exige le serveur de jeu quand plusieurs cycles sont en cours', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>()
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<CreateOpDialog guildId={TEST_GUILD.id} board={{ ...BOARD, cycles: twoCycles }} />)

    await user.click(screen.getByRole('button', { name: /Nouvelle op/u }))
    await user.click(screen.getByRole('button', { name: 'Créer l’op' }))

    expect(screen.getByText('Choisissez le serveur de jeu de l’op.')).toBeVisible()
    expect(fetchMock).not.toHaveBeenCalled()
  })
})
