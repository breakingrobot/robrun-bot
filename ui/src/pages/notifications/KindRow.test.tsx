// Réglage d'un type de notification : un clic choisit la façon d'être prévenu ; les rappels d'op sont imposés.

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { NotificationKindView, NotificationSettings } from '@/api/types'
import { KindRow } from '@/pages/notifications/KindRow'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const RAID: NotificationKindView = {
  kind: 'raid',
  label: 'Alerte raid (défenseurs en jeu)',
  description: 'Une base du clan est attaquée pendant une partie.',
  imposed: false,
  choice: null,
  staffDefault: 'mention',
  factoryDefault: 'dm',
  effective: 'mention',
}

const SETTINGS: NotificationSettings = { kinds: [RAID], quiet: null, canAdjust: true, canEditDefaults: false }

describe('réglage d’un type de notification', () => {
  it('un clic sur « Rien » enregistre le choix de la personne', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse(SETTINGS))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<KindRow guildId={TEST_GUILD.id} kind={RAID} scope="me" disabled={false} />)
    expect(screen.getByText('Défaut du serveur · Mention')).toBeVisible()
    expect(screen.getByRole('radio', { name: 'Défaut (mention)' })).toBeChecked()

    await user.click(screen.getByRole('radio', { name: 'Rien' }))

    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/notifications/types/raid`)
    expect(init?.method).toBe('PUT')
    expect(init?.body).toBe(JSON.stringify({ delivery: 'off' }))
  })

  it('le staff règle le défaut du serveur, retour possible au défaut d’usine', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse(SETTINGS))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<KindRow guildId={TEST_GUILD.id} kind={RAID} scope="server" disabled={false} />)
    expect(screen.getByRole('radio', { name: 'Mention' })).toBeChecked()

    await user.click(screen.getByRole('radio', { name: 'Usine (message privé)' }))

    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/notifications/defauts/raid`)
    expect(init?.body).toBe(JSON.stringify({ delivery: null }))
  })

  it('un rappel d’op imposé ne se règle pas', () => {
    const op = { ...RAID, kind: 'rappel_op', label: 'Rappels d’op', imposed: true, effective: 'dm' as const }
    renderInGuild(<KindRow guildId={TEST_GUILD.id} kind={op} scope="me" disabled={false} />)
    expect(screen.getByText('Imposé : toujours en message privé')).toBeVisible()
    expect(screen.queryByRole('radio')).not.toBeInTheDocument()
  })
})
