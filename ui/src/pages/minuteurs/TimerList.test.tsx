// Mes minuteurs : relancer et arrêter les siens ; hors du clan, seulement arrêter.

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { TimerView } from '@/api/types'
import { TimerList } from '@/pages/minuteurs/TimerList'
import { renderInGuild, TEST_GUILD } from '@/test/render'

const TIMER: TimerView = {
  id: 't1',
  kind: 'culture',
  name: 'Plants',
  owner: { id: '42', name: 'Elodie', avatarUrl: null },
  seconds: 2400,
  custom: false,
  startedAt: '2026-12-05T20:00:00Z',
  dueAt: '2026-12-05T20:40:00Z',
  finishedAt: null,
  mine: true,
}
const NOW = Date.parse('2026-12-05T20:30:00Z')

const list = (canAct: boolean) => (
  <TimerList
    guildId={TEST_GUILD.id}
    id="mes-minuteurs"
    title="Mes minuteurs"
    description=""
    empty="Aucun minuteur"
    timers={[TIMER]}
    personal
    canAct={canAct}
    now={NOW}
  />
)

describe('mes minuteurs', () => {
  it('arrête un minuteur et montre le temps restant', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => Promise.resolve(new Response(null, { status: 204 })))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(list(true))
    expect(screen.getByText('10 min')).toBeVisible()
    expect(screen.getByRole('button', { name: /Relancer/u })).toBeVisible()

    await user.click(screen.getByRole('button', { name: /Arrêter/u }))
    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect([url, init?.method]).toStrictEqual([`/api/guilds/${TEST_GUILD.id}/minuteurs/t1`, 'DELETE'])
  })

  it('hors du clan, on peut encore arrêter mais pas relancer', () => {
    renderInGuild(list(false))
    expect(screen.getByRole('button', { name: /Arrêter/u })).toBeVisible()
    expect(screen.queryByRole('button', { name: /Relancer/u })).not.toBeInTheDocument()
  })
})
