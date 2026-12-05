// Vote du prochain serveur : une voix par membre, déplacée d'une proposition à l'autre (jamais retirée).

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { Vote } from '@/api/types'
import { VoteSection } from '@/pages/cycles/VoteSection'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const VOTE: Vote = {
  proposals: [
    { id: 'p1', serverId: 'EU-0 2203', serverName: 'Lande Haute', votes: 3, mine: false },
    { id: 'p2', serverId: 'EU-2 0917', serverName: null, votes: 2, mine: true },
  ],
}

describe('vote du prochain serveur', () => {
  it('sa proposition actuelle n’est pas cliquable : revoter ne retire pas la voix', () => {
    renderInGuild(<VoteSection vote={VOTE} canVote />)
    const mine = screen.getByRole('button', { name: 'Votre choix' })
    expect(mine).toHaveAttribute('aria-pressed', 'true')
    expect(mine).toBeDisabled()
  })

  it('voter pour une autre proposition y déplace la voix', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse(VOTE))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<VoteSection vote={VOTE} canVote />)

    await user.click(screen.getByRole('button', { name: 'Voter' }))

    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/propositions/p1/vote`)
    expect(init?.method).toBe('PUT')
  })

  it('sans `cycle.voter` : propositions visibles, ni vote ni proposition', () => {
    renderInGuild(<VoteSection vote={VOTE} canVote={false} />)
    expect(screen.getByText('Lande Haute · EU-0 2203')).toBeVisible()
    expect(screen.queryByRole('button', { name: /Voter|Votre choix|Proposer/u })).not.toBeInTheDocument()
  })
})
