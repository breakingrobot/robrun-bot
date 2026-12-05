// Écran de guerre : droits de la page et des encadrés (les requêtes sans droit ne partent pas).

import { QueryClientProvider } from '@tanstack/react-query'
import { createMemoryHistory, createRootRoute, createRouter, RouterProvider } from '@tanstack/react-router'
import { render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'

import type { GuildAccess, OpsBoard } from '@/api/types'
import { GuildContext } from '@/lib/guild-context'
import { GuerreScreen } from '@/pages/guerre/GuerreScreen'
import { createTestQueryClient, jsonResponse, TEST_GUILD, TEST_ME } from '@/test/render'

const BOARD: OpsBoard = {
  upcoming: [],
  past: [],
  canCreate: false,
  canSeeAttendance: false,
  kinds: [],
  maxSize: 30,
  cycles: [],
}

/** Écran rendu sous un routeur minimal (liens « Fermer » et « Accès refusé »), avec les droits donnés. */
const renderAs = (guild: GuildAccess) => {
  const root = createRootRoute({
    component: () => (
      <GuildContext value={{ guild, me: TEST_ME, userId: '1' }}>
        <GuerreScreen wanted={undefined} onPick={vi.fn<(opId: string) => void>()} />
      </GuildContext>
    ),
  })
  const router = createRouter({ routeTree: root, history: createMemoryHistory({ initialEntries: ['/'] }) })
  return render(
    <QueryClientProvider client={createTestQueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  )
}

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('GuerreScreen', () => {
  it('refuse l’accès sans op.repondre, sans rien charger', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>()
    vi.stubGlobal('fetch', fetch)
    renderAs({ ...TEST_GUILD, perms: ['steam.voir', 'raid.alerter'] })
    expect(await screen.findByText(/réservé aux membres du clan/u)).toBeInTheDocument()
    expect(fetch).not.toHaveBeenCalled()
  })

  it('ne charge ni le raid ni l’accueil sans leurs droits', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(() => jsonResponse(BOARD))
    vi.stubGlobal('fetch', fetch)
    renderAs({ ...TEST_GUILD, isAdmin: false, inGroup: true, perms: ['op.repondre'] })
    expect(await screen.findByText('Aucune op ouverte')).toBeInTheDocument()
    const urls = fetch.mock.calls.map(([url]) => String(url))
    expect(urls.some((url) => url.includes('/ops'))).toBe(true)
    expect(urls.some((url) => url.includes('/raid') || url.includes('/accueil'))).toBe(false)
  })
})
