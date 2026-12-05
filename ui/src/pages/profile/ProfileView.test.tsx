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
})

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
})
