// Proposer un bon plan : la saisie est vérifiée avant l'envoi.

import { screen, within } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import { ProposeDialog } from '@/pages/bonsplans/ProposeDialog'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const CATEGORIES = [
  { code: 'argent' as const, label: 'Argent et revente', emoji: '💰' },
  { code: 'braquage' as const, label: 'Braquages', emoji: '🏦' },
]

describe('proposer un bon plan', () => {
  it('vérifie la saisie puis envoie la proposition', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ id: 'p1', title: 'Revente au port' }, 201))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<ProposeDialog guildId={TEST_GUILD.id} categories={CATEGORIES} />)

    await user.click(screen.getByRole('button', { name: /Proposer un bon plan/u }))
    const dialog = screen.getByRole('dialog')
    await user.type(within(dialog).getByLabelText('Titre'), 'Revente au port')
    await user.type(within(dialog).getByLabelText('Le bon plan'), 'Le port rachète plus cher le soir.')
    await user.click(within(dialog).getByRole('button', { name: 'Envoyer' }))
    expect(within(dialog).getByRole('alert')).toHaveTextContent('Choisissez une catégorie.')
    expect(fetchMock).not.toHaveBeenCalled()

    await user.click(within(dialog).getByRole('radio', { name: /Braquages/u }))
    await user.click(within(dialog).getByRole('button', { name: 'Envoyer' }))
    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/bons-plans`)
    expect(init?.body).toBe(
      JSON.stringify({
        title: 'Revente au port',
        body: 'Le port rachète plus cher le soir.',
        category: 'braquage',
        link: null,
      }),
    )
  })
})
