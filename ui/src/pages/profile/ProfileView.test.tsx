// Fiche d'un membre : passer d'une fiche à l'autre ne garde jamais la saisie de la précédente.

import { QueryClientProvider } from '@tanstack/react-query'
import { screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'

import type { GuildAccess, MemberSheet } from '@/api/types'
import { GuildContext } from '@/lib/guild-context'
import { ProfileView } from '@/pages/profile/ProfileView'
import { createTestQueryClient, renderInGuild, TEST_GUILD, TEST_ME } from '@/test/render'

const sheet = (id: string, name: string, slot: string | null): MemberSheet => ({
  member: { id, name, avatarUrl: null },
  me: false,
  linked: false,
  steam: null,
  presence: null,
  slot,
  teams: [],
  playtimeByDay: [],
  steamPlaytime: null,
})

const STEAM = {
  steamId: '76561198000000001',
  personaName: 'Brakk',
  avatarUrl: null,
  profileUrl: 'https://steamcommunity.com/profiles/76561198000000001',
  verified: true,
  hidden: false,
}

const STAFF: GuildAccess = { ...TEST_GUILD, perms: [...TEST_GUILD.perms, 'membre.fiche', 'equipe.gerer'] }

describe('fiche d’un membre', () => {
  it('le créneau affiché suit la fiche ouverte (pas celui de la fiche précédente)', () => {
    const client = createTestQueryClient()
    const wrap = (view: MemberSheet) => (
      <QueryClientProvider client={client}>
        <GuildContext value={{ guild: STAFF, me: TEST_ME, userId: TEST_ME.user?.id ?? '' }}>
          <ProfileView sheet={view} />
        </GuildContext>
      </QueryClientProvider>
    )
    const { rerender } = renderInGuild(wrap(sheet('1', 'Brakk', '21 h - 1 h')), client)
    expect(screen.getByRole('textbox', { name: 'Créneau habituel' })).toHaveValue('21 h - 1 h')

    rerender(wrap(sheet('2', 'Nyx', null)))
    expect(screen.getByRole('textbox', { name: 'Créneau habituel' })).toHaveValue('')

    rerender(wrap(sheet('2', 'Nyx', '18 h - 20 h')))
    expect(screen.getByRole('textbox', { name: 'Créneau habituel' })).toHaveValue('18 h - 20 h')
  })

  it('montre le temps relevé sur Steam à côté du temps mesuré par le bot', () => {
    const linked: MemberSheet = {
      ...sheet('1', 'Brakk', null),
      linked: true,
      steam: STEAM,
      steamPlaytime: { totalMinutes: 1234, recentMinutes: 56, private: false, checkedAt: '2026-12-05T09:30:00Z' },
    }
    renderInGuild(<ProfileView sheet={linked} />)
    expect(screen.getByText('Temps total Steam').nextSibling).toHaveTextContent('20 h 34 min')
    expect(screen.getByText('2 dernières semaines (Steam)').nextSibling).toHaveTextContent('56 min')
    expect(screen.getByText('7 derniers jours')).toBeInTheDocument()
  })

  it('des détails de jeu privés donnent la marche à suivre', () => {
    const hidden: MemberSheet = {
      ...sheet('1', 'Brakk', null),
      me: true,
      linked: true,
      steam: STEAM,
      steamPlaytime: { totalMinutes: null, recentMinutes: null, private: true, checkedAt: '2026-12-05T09:30:00Z' },
    }
    renderInGuild(<ProfileView sheet={hidden} />)
    expect(screen.getByText('Détails de jeu privés sur Steam')).toBeInTheDocument()
    expect(screen.getByText(/Paramètres de confidentialité/u)).toHaveTextContent('« Détails du jeu » sur Public')
    expect(screen.queryByText('Temps total Steam')).not.toBeInTheDocument()
    expect(screen.getByText(/^Relevé /u)).toBeInTheDocument()
  })
})
