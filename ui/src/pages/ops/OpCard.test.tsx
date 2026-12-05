// Carte d'une op : réponse en un clic, composition par trios, actions réservées à `op.creer`.

import { screen, within } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { OpView } from '@/api/types'
import { OpCard } from '@/pages/ops/OpCard'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const elodie = { id: '42', name: 'Elodie', avatarUrl: null }
const bruno = { id: '43', name: 'Bruno', avatarUrl: null }
const chloe = { id: '44', name: 'Chloé', avatarUrl: null }

const OP: OpView = {
  id: 'op1',
  kind: 'commerce',
  title: 'Port',
  label: '🏪 Conflit de commerce · Port',
  size: 3,
  startsAt: '2026-12-05T16:30:00Z',
  endsAt: '2026-12-05T17:00:00Z',
  phases: [
    { phase: 'encheres', startsAt: '2026-12-05T13:00:00Z', endsAt: '2026-12-05T15:30:00Z' },
    { phase: 'pause', startsAt: '2026-12-05T15:30:00Z', endsAt: '2026-12-05T16:30:00Z' },
    { phase: 'combat', startsAt: '2026-12-05T16:30:00Z', endsAt: '2026-12-05T17:00:00Z' },
  ],
  currentPhase: 'encheres',
  server: 'EU-0 1810 · Burning Peak',
  createdBy: bruno,
  messageUrl: 'https://discord.com/channels/1/2/3',
  voiceChannelId: null,
  closedAt: null,
  outcome: null,
  resultNote: null,
  responses: [{ member: bruno, status: 'present', fromAbsence: false, respondedAt: '2026-12-05T10:00:00Z' }],
  counts: { present: 1, retard: 0, absent: 0 },
  mine: 'present',
  composition: {
    neededTrios: 1,
    completeTrios: 0,
    free: [],
    teams: [
      {
        teamId: 't1',
        name: 'Alpha',
        titulaires: [
          { member: elodie, status: null },
          { member: bruno, status: 'present' },
          { member: chloe, status: 'absent' },
        ],
        fill: [],
        missing: 2,
        suggested: [elodie],
        absent: false,
      },
    ],
  },
}

const NOW = Date.parse('2026-12-05T14:00:00Z')

describe('carte d’une op', () => {
  it('montre la phase en cours, les réponses et la composition', () => {
    renderInGuild(<OpCard guildId={TEST_GUILD.id} op={OP} canAnswer canManage={false} now={NOW} />)
    expect(screen.getByText('Enchères en cours')).toBeVisible()
    const trio = screen.getByRole('listitem', { name: 'Trio Alpha' })
    expect(within(trio).getByText('2 places')).toBeVisible()
    expect(within(trio).getByText('Pas répondu')).toBeVisible()
    expect(within(trio).getByText('Proposés : Elodie')).toBeVisible()
  })

  it('la réponse en cours est enfoncée ; sans `op.creer`, pas de clôture', () => {
    renderInGuild(<OpCard guildId={TEST_GUILD.id} op={OP} canAnswer canManage={false} now={NOW} />)
    expect(screen.getByRole('button', { name: /Présent/u })).toHaveAttribute('aria-pressed', 'true')
    expect(screen.queryByRole('button', { name: /Clore/u })).not.toBeInTheDocument()
  })

  it('répondre « Retard » envoie la réponse', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ ...OP, mine: 'retard' }))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<OpCard guildId={TEST_GUILD.id} op={OP} canAnswer canManage={false} now={NOW} />)

    await user.click(screen.getByRole('button', { name: /Retard/u }))

    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/ops/op1/reponse`)
    expect(init?.method).toBe('PUT')
    expect(init?.body).toBe(JSON.stringify({ status: 'retard' }))
  })

  it('hors du clan, pas de boutons de réponse ; une op close n’en a plus non plus', () => {
    const { unmount } = renderInGuild(<OpCard guildId={TEST_GUILD.id} op={OP} canAnswer={false} canManage now={NOW} />)
    expect(screen.queryByRole('group', { name: /Votre réponse/u })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: /Clore/u })).toBeVisible()
    unmount()
    const closed: OpView = { ...OP, closedAt: '2026-12-05T17:10:00Z', outcome: 'reussie', currentPhase: null }
    renderInGuild(<OpCard guildId={TEST_GUILD.id} op={closed} canAnswer canManage now={NOW} />)
    expect(screen.getByText('Réussie')).toBeVisible()
    expect(screen.queryByRole('group', { name: /Votre réponse/u })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Clore/u })).not.toBeInTheDocument()
  })
})
