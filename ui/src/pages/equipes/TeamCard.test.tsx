// Carte d'une équipe : places du trio, remplaçants et inscription de la personne connectée.

import { screen, within } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { Board, MemberRef, TeamMemberView, TeamView } from '@/api/types'
import { BoardContext } from '@/pages/equipes/board-context'
import type { BoardContextValue } from '@/pages/equipes/board-context'
import { TeamCard } from '@/pages/equipes/TeamCard'
import { renderInGuild, TEST_ME } from '@/test/render'

const ref = (id: string, name: string): MemberRef => ({ id, name, avatarUrl: null })
const seat = (member: MemberRef): TeamMemberView => ({ member, slot: null, inGame: false })

const CAPTAIN = ref('3120000000000000099', 'Brakk')

const team = (overrides: Partial<TeamView> = {}): TeamView => ({
  id: 'equipe-1',
  cycleId: 'cycle-1',
  name: 'Les Rapaces',
  color: 0xe1_1d_48,
  captain: CAPTAIN,
  titulaires: [seat(CAPTAIN)],
  remplacants: [],
  full: false,
  trioInGame: false,
  canManage: false,
  ...overrides,
})

const board = (teams: TeamView[], titulaireOf: string | null = null): Board => ({
  cycle: {
    id: 'cycle-1',
    serverId: 'EU-0 1810',
    serverName: null,
    openedAt: '2026-12-01T18:00:00Z',
    wipeAt: '2026-12-08T18:00:00Z',
    wipeSource: 'calcul',
    closedAt: null,
    day: 4,
    secondsLeft: 3600,
  },
  teams,
  reserve: [],
  me: { linked: true, titulaireOf, remplacantOf: [], inReserve: false, slot: null },
  canManageAll: false,
})

const renderCard = (view: TeamView, context: Partial<BoardContextValue> = {}) => {
  const act = vi.fn<BoardContextValue['act']>()
  const value: BoardContextValue = {
    guildId: '1187000000000000042',
    board: board([view]),
    otherCycles: [],
    canJoin: true,
    pending: false,
    act,
    move: vi.fn<BoardContextValue['move']>(),
    ...context,
  }
  renderInGuild(
    <BoardContext value={value}>
      <TeamCard team={view} />
    </BoardContext>,
  )
  return { act, card: screen.getByRole('article', { name: 'Équipe Les Rapaces' }) }
}

describe('carte d’une équipe', () => {
  it('propose la première place libre du trio et inscrit comme titulaire', async () => {
    const user = userEvent.setup()
    const { act, card } = renderCard(team())

    expect(within(card).getByText('Trio · 1/3')).toBeVisible()
    expect(within(card).getAllByText('Place libre')).toHaveLength(2)
    await user.click(within(card).getByRole('button', { name: 'Prendre la place' }))

    expect(act).toHaveBeenCalledWith({ kind: 'join', teamId: 'equipe-1', body: { role: 'titulaire' } })
  })

  it('titulaire ailleurs : reste remplaçant possible, pas de place dans le trio', async () => {
    const user = userEvent.setup()
    const view = team()
    const { act, card } = renderCard(view, { board: board([view], 'equipe-2') })

    expect(within(card).queryByRole('button', { name: 'Prendre la place' })).not.toBeInTheDocument()
    await user.click(within(card).getByRole('button', { name: 'Rejoindre comme remplaçant' }))

    expect(act).toHaveBeenCalledWith({ kind: 'join', teamId: 'equipe-1', body: { role: 'remplacant' } })
  })

  it('déjà dans l’équipe : aucun bouton d’inscription', () => {
    const me = ref(TEST_ME.user?.id ?? '', 'Léo Marchetti')
    const { card } = renderCard(team({ remplacants: [seat(me)] }))
    expect(within(card).queryByRole('button', { name: /Prendre la place|Rejoindre/u })).not.toBeInTheDocument()
  })

  it('trio au complet et en jeu : le badge le signale, plus de place libre', () => {
    const full = team({
      titulaires: [seat(CAPTAIN), seat(ref('2', 'Nyx')), seat(ref('3', 'Vale'))],
      full: true,
      trioInGame: true,
    })
    const { card } = renderCard(full, { canJoin: false })
    expect(within(card).getByText('Trio en jeu')).toBeVisible()
    expect(within(card).queryByText('Place libre')).not.toBeInTheDocument()
    expect(within(card).queryByRole('button', { name: /Rejoindre/u })).not.toBeInTheDocument()
  })

  it('capitaine : modifier oui, supprimer non (réservé au staff, comme sur Discord)', async () => {
    const user = userEvent.setup()
    const view = team({ canManage: true })
    const { card } = renderCard(view)
    await user.click(within(card).getByRole('button', { name: 'Gérer l’équipe Les Rapaces' }))
    expect(await screen.findByRole('menuitem', { name: 'Modifier le nom et la couleur' })).toBeVisible()
    expect(screen.queryByRole('menuitem', { name: 'Supprimer l’équipe' })).not.toBeInTheDocument()
  })

  it('staff : la suppression est proposée', async () => {
    const user = userEvent.setup()
    const view = team({ canManage: true })
    const { card } = renderCard(view, { board: { ...board([view]), canManageAll: true } })
    await user.click(within(card).getByRole('button', { name: 'Gérer l’équipe Les Rapaces' }))
    expect(await screen.findByRole('menuitem', { name: 'Supprimer l’équipe' })).toBeVisible()
  })
})
