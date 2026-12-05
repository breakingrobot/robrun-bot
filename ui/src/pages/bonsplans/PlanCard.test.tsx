// Fiche d'un bon plan : chacun ne voit que ses gestes ; voter, valider, refuser avec motif.

import { screen, within } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { BonPlanView } from '@/api/types'
import { PlanCard } from '@/pages/bonsplans/PlanCard'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const PLAN: BonPlanView = {
  id: 'p1',
  title: 'Revente au port',
  body: 'Le port rachète 20 % plus cher le soir.',
  category: 'argent',
  link: 'https://x.io/capture.png',
  status: 'valide',
  author: { id: '42', name: 'Elodie', avatarUrl: null },
  createdAt: '2026-12-05T18:00:00Z',
  reviewedBy: null,
  reviewedAt: null,
  reviewNote: null,
  votes: 2,
  voted: false,
  mine: false,
  canVote: true,
  canReview: false,
  canWithdraw: false,
}

const ARGENT = { code: 'argent' as const, label: 'Argent et revente', emoji: '💰' }
const NOW = Date.parse('2026-12-05T20:00:00Z')

const card = (plan: BonPlanView) =>
  renderInGuild(
    <ul>
      <PlanCard guildId={TEST_GUILD.id} plan={plan} category={ARGENT} now={NOW} />
    </ul>,
  )

describe('fiche d’un bon plan', () => {
  it('un membre vote 👍 d’un clic', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ ...PLAN, votes: 3, voted: true }))
    vi.stubGlobal('fetch', fetchMock)
    card(PLAN)
    expect(screen.getByRole('link', { name: /capture\.png/u })).toHaveAttribute('rel', 'noopener noreferrer nofollow')
    await user.click(screen.getByRole('button', { name: /Utile · 2/u }))
    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/bons-plans/p1/vote`)
    expect(init?.method).toBe('PUT')
  })

  it('sans droit, aucun bouton', () => {
    card({ ...PLAN, canVote: false })
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
  })

  it('le staff valide ou refuse une proposition avec un motif', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ ...PLAN, status: 'refuse' }))
    vi.stubGlobal('fetch', fetchMock)
    card({ ...PLAN, status: 'en_attente', canVote: false, canReview: true })
    expect(screen.getByText('En attente')).toBeVisible()
    expect(screen.getByRole('button', { name: /Valider/u })).toBeVisible()

    await user.click(screen.getByRole('button', { name: /Refuser/u }))
    const dialog = screen.getByRole('dialog')
    await user.type(within(dialog).getByLabelText('Motif'), '  Déjà connu ')
    await user.click(within(dialog).getByRole('button', { name: 'Refuser' }))
    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/bons-plans/p1/decision`)
    expect(init?.body).toBe(JSON.stringify({ verdict: 'refuser', reason: 'Déjà connu' }))
  })
})
