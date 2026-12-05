// Page des cibles servie par la maquette de l'API : une fiche demandée par l'adresse qui n'existe pas (lien
// ancien, cible hors de la galerie) le dit au lieu de ne rien ouvrir.

import { QueryClientProvider } from '@tanstack/react-query'
import { createMemoryHistory, RouterProvider } from '@tanstack/react-router'
import { render, screen, waitFor } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import { createAppRouter } from '@/router'
import { createTestQueryClient } from '@/test/render'

const GUILD = '1187000000000000042'

const renderApp = (path: string) => {
  const router = createAppRouter(createTestQueryClient(), createMemoryHistory({ initialEntries: [path] }))
  render(
    <QueryClientProvider client={router.options.context.queryClient}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  )
  return router
}

describe('page des cibles de raid (maquette)', () => {
  beforeEach(() => {
    vi.stubEnv('VITE_MOCK', '1')
  })

  it('« Cible introuvable » quand la fiche de l’adresse n’existe pas', async () => {
    const user = userEvent.setup()
    const router = renderApp(`/serveurs/${GUILD}/cibles?cible=inconnue`)

    const dialog = await screen.findByRole('dialog', { name: 'Cible introuvable' }, { timeout: 5000 })
    expect(dialog).toHaveTextContent('export CSV')
    await user.click(screen.getByRole('button', { name: 'Retour à la galerie' }))
    await waitFor(() => expect(router.state.location.search).toStrictEqual({}))
  })
})
