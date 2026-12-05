// Lancer un minuteur : un clic par type, nom et durée facultatifs vérifiés avant l'envoi.

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { TimerKindChoice } from '@/api/types'
import { StartTimerSection } from '@/pages/minuteurs/StartTimerSection'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const KINDS: TimerKindChoice[] = [
  { kind: 'culture', label: 'Culture', seconds: 2400 },
  { kind: 'labo', label: 'Labo', seconds: 3600 },
]

describe('lancer un minuteur', () => {
  it('lance le type choisi avec sa durée calculée', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ id: 't1', name: 'Culture' }, 201))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<StartTimerSection guildId={TEST_GUILD.id} kinds={KINDS} canAct />)
    expect(screen.getByRole('button', { name: /Culture.*40 min/u })).toBeVisible()

    await user.click(screen.getByRole('button', { name: /Labo/u }))
    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/minuteurs`)
    expect(init?.method).toBe('POST')
    expect(init?.body).toBe(JSON.stringify({ kind: 'labo' }))
  })

  it('envoie le nom et la durée saisis, après vérification', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ id: 't1', name: 'Nord' }, 201))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<StartTimerSection guildId={TEST_GUILD.id} kinds={KINDS} canAct />)

    await user.type(screen.getByLabelText('Nom'), 'Nord')
    await user.type(screen.getByLabelText('Durée à la main'), '2000')
    await user.click(screen.getByRole('button', { name: /Culture/u }))
    expect(screen.getByRole('alert')).toHaveTextContent('La durée va de 1 à 1440 minutes (24 h).')
    expect(fetchMock).not.toHaveBeenCalled()

    await user.clear(screen.getByLabelText('Durée à la main'))
    await user.type(screen.getByLabelText('Durée à la main'), '90')
    await user.click(screen.getByRole('button', { name: /Culture/u }))
    expect(fetchMock.mock.calls[0]?.[1]?.body).toBe(JSON.stringify({ kind: 'culture', name: 'Nord', minutes: 90 }))
  })

  it('hors du clan, rien à lancer', () => {
    renderInGuild(<StartTimerSection guildId={TEST_GUILD.id} kinds={KINDS} canAct={false} />)
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
  })
})
