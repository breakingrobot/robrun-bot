// Carte d'une annonce : patch note, lien Steam, résumé du staff ; un Lead du clan rédige ou retire le résumé.

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { AnnonceView } from '@/api/types'
import { AnnonceCard } from '@/pages/annonces/AnnonceCard'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const marc = { id: '46', name: 'Marc', avatarUrl: null }

const ANNONCE: AnnonceView = {
  id: 'a1',
  title: 'Patch 0.3.2',
  url: 'https://store.steampowered.com/news/app/4262460/view/5123',
  author: 'Kefir',
  publishedAt: '2026-12-05T18:00:00Z',
  status: 'publiee',
  messageUrl: 'https://discord.com/channels/1/2/3',
  bodyHtml: '<h2>Fixes</h2><ul><li><strong>Crash</strong> corrigé</li></ul>',
  imageUrl: null,
  summary: null,
  summaryBy: null,
  summaryAt: null,
}

describe('carte d’une annonce', () => {
  it('montre la patch note et ses liens', () => {
    renderInGuild(<AnnonceCard guildId={TEST_GUILD.id} annonce={ANNONCE} canManage={false} />)
    expect(screen.getByRole('heading', { name: 'Patch 0.3.2' })).toBeVisible()
    expect(screen.getByRole('link', { name: /Voir sur Steam/u })).toHaveAttribute('href', ANNONCE.url)
    expect(screen.getByRole('link', { name: /Message Discord/u })).toHaveAttribute('href', ANNONCE.messageUrl)
    expect(screen.getByText('Crash')).toBeInTheDocument()
  })

  it('sans le droit, rien à modifier', () => {
    renderInGuild(<AnnonceCard guildId={TEST_GUILD.id} annonce={ANNONCE} canManage={false} />)
    expect(screen.getByText('Publiée sur Discord')).toBeVisible()
    expect(screen.queryByRole('button', { name: /résumé/iu })).not.toBeInTheDocument()
  })

  it('un Lead rédige le résumé', async () => {
    const user = userEvent.setup()
    const saved = { ...ANNONCE, summary: 'Raids rééquilibrés.', summaryBy: marc, summaryAt: ANNONCE.publishedAt }
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse(saved))
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<AnnonceCard guildId={TEST_GUILD.id} annonce={ANNONCE} canManage />)

    await user.click(screen.getByRole('button', { name: /Rédiger un résumé/u }))
    await user.type(screen.getByLabelText(/Résumé pour le clan/u), '  Raids rééquilibrés.  ')
    await user.click(screen.getByRole('button', { name: 'Enregistrer le résumé' }))

    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/annonces/a1/resume`)
    expect(init?.method).toBe('PUT')
    expect(init?.body).toBe(JSON.stringify({ summary: 'Raids rééquilibrés.' }))
  })

  it('un résumé vidé est retiré, un résumé trop long n’est pas envoyé', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>(() => jsonResponse({ ...ANNONCE }))
    vi.stubGlobal('fetch', fetchMock)
    const summed = { ...ANNONCE, summary: 'Ancien résumé', summaryBy: marc, summaryAt: ANNONCE.publishedAt }
    renderInGuild(<AnnonceCard guildId={TEST_GUILD.id} annonce={summed} canManage />)
    expect(screen.getByText('Ancien résumé')).toBeVisible()
    expect(screen.getByText(/Marc/u)).toBeVisible()

    await user.click(screen.getByRole('button', { name: /Modifier le résumé/u }))
    const field = screen.getByLabelText(/Résumé pour le clan/u)
    await user.clear(field)
    await user.click(field)
    await user.paste('x'.repeat(1001))
    expect(screen.getByText('Le résumé tient en 1000 caractères au plus.')).toBeVisible()
    expect(screen.getByRole('button', { name: 'Enregistrer le résumé' })).toBeDisabled()

    await user.clear(field)
    await user.click(screen.getByRole('button', { name: 'Retirer le résumé' }))
    const [, init] = fetchMock.mock.calls[0] ?? []
    expect(init?.body).toBe(JSON.stringify({ summary: '' }))
  })
})
