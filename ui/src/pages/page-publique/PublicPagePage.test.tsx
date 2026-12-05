// Page publique d'un clan servie par le routeur complet, sans connexion : publiée, absente, ou bot en panne.

import { QueryClientProvider } from '@tanstack/react-query'
import { createMemoryHistory, RouterProvider } from '@tanstack/react-router'
import { render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'

import type { Me, PublicPage } from '@/api/types'
import { createAppRouter } from '@/router'
import { createTestQueryClient, jsonResponse } from '@/test/render'

const GUILD = '1187000000000000042'
const ANONYMOUS: Me = { user: null, loginEnabled: true, loginUrl: '/login', tickets: false, guilds: [] }

/** Le bot répond `/api/me` sans connexion, et `publicPage` à la page publique. */
const serve = (publicPage: () => Promise<Response>) =>
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>((input) => (String(input).startsWith('/api/public/') ? publicPage() : jsonResponse(ANONYMOUS))),
  )

const renderAt = (path: string) => {
  const router = createAppRouter(createTestQueryClient(), createMemoryHistory({ initialEntries: [path] }))
  render(
    <QueryClientProvider client={router.options.context.queryClient}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  )
}

describe('page publique du clan', () => {
  it('montre le clan et le bouton « Postuler »', async () => {
    const page: PublicPage = {
      name: 'Les Robots',
      logoUrl: null,
      text: 'On recrute.',
      headcount: 1,
      applyUrl: 'https://discord.gg/robots',
    }
    serve(() => jsonResponse(page))
    renderAt(`/clan/${GUILD}`)
    expect(await screen.findByRole('heading', { level: 1, name: 'Les Robots' }, { timeout: 5000 })).toBeVisible()
    expect(screen.getByText('1 membre')).toBeVisible()
    expect(screen.getByRole('link', { name: /Postuler/u })).toHaveAttribute('href', 'https://discord.gg/robots')
  })

  it('désactivée, elle est introuvable', async () => {
    serve(() => jsonResponse({ error: "Cette page n'existe pas ou n'est pas publiée." }, 404))
    renderAt(`/clan/${GUILD}`)
    expect(await screen.findByText(/n’a pas de page publique/u, {}, { timeout: 5000 })).toBeVisible()
  })

  it('une panne du bot ne passe pas pour une page absente', async () => {
    serve(() => jsonResponse({ error: 'Erreur interne : réessaie dans un instant.' }, 500))
    renderAt(`/clan/${GUILD}`)
    expect(await screen.findByText(/Erreur interne/u, {}, { timeout: 5000 })).toBeVisible()
    expect(screen.queryByText(/n’a pas de page publique/u)).not.toBeInTheDocument()
  })
})
