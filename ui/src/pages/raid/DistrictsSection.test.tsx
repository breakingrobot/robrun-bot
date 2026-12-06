// Districts du serveur : liste avec leurs usages ; le staff (`raid.districts`) corrige, fusionne un doublon et
// retire un district qui ne sert plus.

import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'

import type { DistrictList } from '@/api/types'
import { DistrictsSection } from '@/pages/raid/DistrictsSection'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const elodie = { id: '42', name: 'Elodie', avatarUrl: null }
const ROCK = { id: 'd1', name: 'Fall Rock', tier: 2, label: 'Fall Rock T2', bases: 2, cibles: 1, createdBy: null }
const NORD = { id: 'd2', name: 'Exemple Nord', tier: 1, label: 'Exemple Nord T1', bases: 0, cibles: 0, createdBy: null }

const serve = (list: DistrictList) => {
  const fetchMock = vi.fn<typeof fetch>((_url, init) =>
    init?.method === 'PUT'
      ? jsonResponse({
          district: { id: 'd1', name: 'Fall Rock', tier: 3, label: 'Fall Rock T3' },
          merged: false,
          changed: true,
        })
      : jsonResponse(list),
  )
  vi.stubGlobal('fetch', fetchMock)
  return fetchMock
}

describe('DistrictsSection', () => {
  afterEach(() => vi.unstubAllGlobals())

  it('sans le droit, la liste se lit sans bouton', async () => {
    serve({ districts: [ROCK, NORD], canManage: false })
    renderInGuild(<DistrictsSection guildId={TEST_GUILD.id} />)

    expect(await screen.findByText('Fall Rock T2')).toBeVisible()
    expect(screen.getByText('2 bases · 1 cible')).toBeVisible()
    expect(screen.queryByRole('button', { name: /Corriger/u })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Retirer/u })).not.toBeInTheDocument()
  })

  it('sans cible.voir, le compteur des cibles est masqué', async () => {
    serve({ districts: [{ ...ROCK, cibles: null }], canManage: false })
    renderInGuild(<DistrictsSection guildId={TEST_GUILD.id} />)
    expect(await screen.findByText('2 bases')).toBeVisible()
  })

  it('une erreur de chargement se dit, avec de quoi réessayer', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn<typeof fetch>(() => jsonResponse({ error: 'Le bot ne répond pas.' }, 500)),
    )
    renderInGuild(<DistrictsSection guildId={TEST_GUILD.id} />)
    expect(await screen.findByRole('alert')).toHaveTextContent('Le bot ne répond pas.')
    expect(screen.getByRole('button', { name: 'Réessayer' })).toBeVisible()
  })

  it('le staff corrige le niveau, et ne retire qu’un district inutilisé', async () => {
    const user = userEvent.setup()
    const fetchMock = serve({ districts: [{ ...ROCK, createdBy: elodie }, NORD], canManage: true })
    renderInGuild(<DistrictsSection guildId={TEST_GUILD.id} />)

    await screen.findByText('Fall Rock T2')
    expect(screen.getByText('2 bases · 1 cible · ajouté par Elodie')).toBeVisible()
    expect(screen.queryByRole('button', { name: 'Retirer Fall Rock T2' })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Retirer Exemple Nord T1' })).toBeVisible()

    await user.click(screen.getByRole('button', { name: 'Corriger Fall Rock T2' }))
    const dialog = screen.getByRole('dialog')
    await user.click(within(dialog).getByRole('radio', { name: 'T3' }))
    await user.click(within(dialog).getByRole('button', { name: 'Enregistrer' }))

    const [url, init] = fetchMock.mock.calls.find(([, i]) => i?.method === 'PUT') ?? []
    expect(url).toBe(`/api/guilds/${TEST_GUILD.id}/raid/districts/d1`)
    expect(init?.body).toBe(JSON.stringify({ name: 'Fall Rock', tier: 3 }))
  })

  it('le nom d’un autre district annonce une fusion', async () => {
    const user = userEvent.setup()
    serve({ districts: [ROCK, NORD], canManage: true })
    renderInGuild(<DistrictsSection guildId={TEST_GUILD.id} />)

    await user.click(await screen.findByRole('button', { name: 'Corriger Exemple Nord T1' }))
    const dialog = screen.getByRole('dialog')
    const name = within(dialog).getByLabelText('Nom')
    await user.clear(name)
    await user.type(name, 'fall rock')
    expect(within(dialog).getByText('Fusion avec Fall Rock T2 : ses bases et cibles s’y ajoutent.')).toBeVisible()
    expect(within(dialog).getByRole('button', { name: 'Fusionner' })).toBeVisible()
    // Le district qui existait garde son niveau.
    expect(within(dialog).getByRole('radio', { name: 'T2' })).toBeChecked()
  })
})
