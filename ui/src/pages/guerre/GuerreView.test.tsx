// Écran de guerre : op suivie avec sa phase et son compte à rebours, trios, alertes, en jeu ; choix d'une autre op.

import { screen, within } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { Home, OpView, OpsBoard, RaidAlertView } from '@/api/types'
import { GuerreView } from '@/pages/guerre/GuerreView'
import { renderInGuild } from '@/test/render'

const bruno = { id: '43', name: 'Bruno', avatarUrl: null }
const elodie = { id: '42', name: 'Elodie', avatarUrl: null }

const PORT: OpView = {
  id: 'port',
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
  currentPhase: 'pause',
  server: 'EU-0 1810',
  createdBy: bruno,
  messageUrl: null,
  voiceChannelId: null,
  closedAt: null,
  outcome: null,
  resultNote: null,
  responses: [
    { member: bruno, status: 'present', fromAbsence: false, respondedAt: '2026-12-05T10:00:00Z' },
    { member: elodie, status: 'retard', fromAbsence: false, respondedAt: '2026-12-05T10:01:00Z' },
  ],
  counts: { present: 1, retard: 1, absent: 0 },
  mine: null,
  composition: {
    neededTrios: 1,
    completeTrios: 0,
    free: [],
    teams: [
      {
        teamId: 't1',
        name: 'Alpha',
        titulaires: [
          { member: bruno, status: 'present' },
          { member: elodie, status: 'retard' },
          { member: { id: '44', name: 'Chloé', avatarUrl: null }, status: null },
        ],
        fill: [],
        missing: 1,
        suggested: [],
        absent: false,
      },
    ],
  },
}

const RAID: OpView = {
  ...PORT,
  id: 'raid',
  kind: 'raid',
  title: 'Raid du soir',
  label: '💣 Raid · Raid du soir',
  startsAt: '2026-12-05T21:00:00Z',
  endsAt: '2026-12-05T22:00:00Z',
  phases: [],
  currentPhase: null,
  composition: null,
}

const BOARD: OpsBoard = {
  upcoming: [PORT, RAID],
  past: [],
  canCreate: false,
  canSeeAttendance: false,
  kinds: [],
  maxSize: 30,
  cycles: [],
}

const ALERT: RaidAlertView = {
  id: 'a1',
  baseId: 'b1',
  teamName: 'Bravo',
  baseLabel: 'District 3 · colonie 12 · terrain 7B',
  raisedBy: elodie,
  raisedAt: '2026-12-05T15:58:00Z',
  warnedCount: 2,
  escalatedAt: null,
  voiceChannelId: null,
  messageUrl: null,
  responders: [bruno],
  mine: false,
  canClose: false,
  closedAt: null,
  closedBy: null,
  outcome: null,
  attacker: null,
}

const HOME: Home = {
  now: '2026-12-05T16:00:00Z',
  inGame: [
    {
      member: bruno,
      steam: {
        steamId: '7656',
        personaName: 'bruno',
        avatarUrl: null,
        profileUrl: 'https://steamcommunity.com/profiles/7656',
        verified: true,
        hidden: false,
      },
      since: '2026-12-05T15:00:00Z',
      team: { id: 't1', name: 'Alpha', color: null },
      voice: null,
    },
  ],
  cycles: [],
  teams: [],
}

const NOW = Date.parse('2026-12-05T16:00:00Z')

describe('GuerreView', () => {
  it('montre l’op en cours, sa phase, le compte à rebours et les trios', () => {
    renderInGuild(
      <GuerreView board={BOARD} raid={[ALERT]} home={HOME} now={NOW} onPick={vi.fn<(opId: string) => void>()} />,
    )
    expect(screen.getByRole('heading', { name: PORT.label })).toBeInTheDocument()
    expect(screen.getByText('Pause en cours')).toBeInTheDocument()
    expect(screen.getByRole('timer')).toHaveTextContent(/Combat dans\s*30:00/u)
    const alpha = screen.getByRole('region', { name: 'Trio Alpha' })
    expect(within(alpha).getByText('Elodie')).toBeInTheDocument()
    expect(within(alpha).getByText('1 place libre')).toBeInTheDocument()
  })

  it('montre les places manquantes, les alertes raid ouvertes et qui est en jeu', () => {
    renderInGuild(
      <GuerreView board={BOARD} raid={[ALERT]} home={HOME} now={NOW} onPick={vi.fn<(opId: string) => void>()} />,
    )
    expect(screen.getByText('Il manque 1 place')).toBeInTheDocument()
    const raid = screen.getByRole('region', { name: 'Alertes raid' })
    expect(within(raid).getByText(/Bravo/u)).toBeInTheDocument()
    const inGame = screen.getByRole('region', { name: 'En jeu' })
    // Bruno est en jeu ; Elodie vient mais n’y est pas vue (compte masqué possible : « vus »).
    expect(within(inGame).getByRole('list')).toHaveTextContent('Bruno')
    expect(within(inGame).getByText(/Pas vus en jeu/u)).toHaveTextContent('Elodie')
  })

  it('suit une autre op ouverte d’un clic', async () => {
    const onPick = vi.fn<(opId: string) => void>()
    renderInGuild(<GuerreView board={BOARD} raid={null} home={null} now={NOW} onPick={onPick} />)
    await userEvent.click(screen.getByRole('button', { name: /Raid du soir/u }))
    expect(onPick).toHaveBeenCalledWith('raid')
    // Sans droit sur le raid ni sur Steam : ces panneaux ne s’affichent pas.
    expect(screen.queryByRole('region', { name: 'Alertes raid' })).not.toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'En jeu' })).not.toBeInTheDocument()
  })

  it('prévient quand l’op demandée est close et quand rien n’est prévu', () => {
    const { unmount } = renderInGuild(
      <GuerreView
        board={BOARD}
        raid={[]}
        home={null}
        now={NOW}
        wanted="old"
        onPick={vi.fn<(opId: string) => void>()}
      />,
    )
    expect(screen.getByText(/L’op demandée est close/u)).toBeInTheDocument()
    expect(screen.getByText('Aucune alerte en cours')).toBeInTheDocument()
    unmount()
    renderInGuild(
      <GuerreView
        board={{ ...BOARD, upcoming: [] }}
        raid={null}
        home={null}
        now={NOW}
        onPick={vi.fn<(opId: string) => void>()}
      />,
    )
    expect(screen.getByText('Aucune op ouverte')).toBeInTheDocument()
  })

  it('montre qui vient sans place dans un trio et les retards des remplaçants', () => {
    const remi = { id: '45', name: 'Rémi', avatarUrl: null }
    const ines = { id: '46', name: 'Inès', avatarUrl: null }
    const composition = PORT.composition && {
      ...PORT.composition,
      free: [ines],
      teams: PORT.composition.teams.map((team) => ({ ...team, fill: [remi] })),
    }
    const port: OpView = {
      ...PORT,
      composition,
      responses: [
        ...PORT.responses,
        { member: remi, status: 'retard', fromAbsence: false, respondedAt: '2026-12-05T10:02:00Z' },
        { member: ines, status: 'present', fromAbsence: false, respondedAt: '2026-12-05T10:03:00Z' },
      ],
    }
    renderInGuild(
      <GuerreView
        board={{ ...BOARD, upcoming: [port] }}
        raid={null}
        home={null}
        now={NOW}
        onPick={vi.fn<(opId: string) => void>()}
      />,
    )
    expect(
      within(screen.getByRole('region', { name: 'Trio Alpha' })).getByText('Rémi').parentElement,
    ).toHaveTextContent('Rémi · retard')
    expect(screen.getByText(/Viennent aussi/u)).toHaveTextContent('Inès')
  })

  it('date une op d’un autre jour et signale un encadré en erreur', () => {
    const later: OpView = { ...RAID, startsAt: '2026-12-08T21:00:00Z', endsAt: '2026-12-08T22:00:00Z' }
    renderInGuild(
      <GuerreView
        board={{ ...BOARD, upcoming: [later] }}
        raid="error"
        home="loading"
        now={NOW}
        onPick={vi.fn<(opId: string) => void>()}
      />,
    )
    expect(screen.getByText(/Début mar\. 8 déc\./u)).toBeInTheDocument()
    expect(within(screen.getByRole('region', { name: 'Alertes raid' })).getByRole('alert')).toHaveTextContent(
      'Alertes indisponibles',
    )
    expect(within(screen.getByRole('region', { name: 'En jeu' })).getByText('Chargement…')).toBeInTheDocument()
  })
})
