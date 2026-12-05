// Heures de silence : saisie vérifiée avant l'envoi, retrait en un clic.

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { NotificationSettings } from '@/api/types'
import { QuietHoursCard } from '@/pages/notifications/QuietHoursCard'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const SETTINGS: NotificationSettings = { kinds: [], quiet: null, canAdjust: true, canEditDefaults: false }

describe('heures de silence', () => {
  it('refuse une heure invalide sans rien envoyer, puis enregistre', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse(SETTINGS))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<QuietHoursCard guildId={TEST_GUILD.id} quiet={null} disabled={false} />)
    const end = screen.getByLabelText('Fin')
    await user.clear(end)
    await user.type(end, '25:00')
    await user.click(screen.getByRole('button', { name: 'Enregistrer' }))
    expect(screen.getByRole('alert')).toHaveTextContent('HH:MM')
    expect(fetchMock).not.toHaveBeenCalled()

    await user.clear(end)
    await user.type(end, '7h30')
    await user.click(screen.getByRole('button', { name: 'Enregistrer' }))
    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/notifications/silence`)
    expect(init?.method).toBe('PUT')
    expect(init?.body).toBe(JSON.stringify({ start: '23:00', end: '7h30' }))
  })

  it('« Retirer le silence » efface les heures', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse(SETTINGS))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<QuietHoursCard guildId={TEST_GUILD.id} quiet={{ start: '00:30', end: '08:00' }} disabled={false} />)
    expect(screen.getByText('Silence de 00:30 à 08:00 (heure de Paris).')).toBeVisible()
    await user.click(screen.getByRole('button', { name: 'Retirer le silence' }))
    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/notifications/silence`)
    expect(init?.method).toBe('DELETE')
  })
})
