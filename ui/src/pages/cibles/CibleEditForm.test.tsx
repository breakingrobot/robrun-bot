// Correction d'une fiche : le district inchangé n'est pas renvoyé (le serveur garde celui de la fiche), et tant
// que la liste des districts n'est pas là, le niveau n'est pas exigé côté site : le serveur tranche.

import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'

import type { CibleView } from '@/api/types'
import { CibleEditForm } from '@/pages/cibles/CibleEditForm'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const elodie = { id: '42', name: 'Elodie', avatarUrl: null }
const ROCK = { id: 'd1', name: 'Fall Rock', tier: 2, label: 'Fall Rock T2' }

const CIBLE: CibleView = {
  id: 'c1',
  name: 'Entrepôt',
  district: ROCK,
  colony: 12,
  clan: null,
  notes: null,
  label: 'Fall Rock T2 · colonie 12',
  status: 'reperee',
  serverId: 'EU-0 1810',
  captures: [1],
  votes: 0,
  mine: true,
  opId: null,
  threadUrl: null,
  createdBy: elodie,
  createdAt: '2026-12-02T10:00:00Z',
  updatedBy: elodie,
  updatedAt: '2026-12-02T10:00:00Z',
  closedAt: null,
  canEdit: true,
}

/** `districts` : `null` rend la liste indisponible. */
const serve = (districts: unknown) => {
  const fetchMock = vi.fn<typeof fetch>((url, init) => {
    if (init?.method === 'PUT') return jsonResponse(CIBLE)
    const missing = String(url).endsWith('/raid/districts') && districts === null
    return missing ? jsonResponse({ error: 'Indisponible.' }, 500) : jsonResponse(districts)
  })
  vi.stubGlobal('fetch', fetchMock)
  return () => {
    const call = fetchMock.mock.calls.find(([, init]) => init?.method === 'PUT')
    return JSON.parse(String(call?.[1]?.body)) as unknown
  }
}

describe('CibleEditForm', () => {
  afterEach(() => vi.unstubAllGlobals())

  it('le district laissé tel quel n’est pas renvoyé', async () => {
    const user = userEvent.setup()
    const sent = serve({ districts: [{ ...ROCK, bases: 0, cibles: 1, createdBy: null }], canManage: false })
    renderInGuild(<CibleEditForm guildId={TEST_GUILD.id} cible={CIBLE} onDone={() => {}} />)

    await user.clear(screen.getByLabelText('Colonie'))
    await user.type(screen.getByLabelText('Colonie'), '5')
    await user.click(screen.getByRole('button', { name: 'Enregistrer' }))
    expect(sent()).toMatchObject({ district: '', tier: null, colony: 5 })
  })

  it('liste des districts indisponible : un district nouveau part sans niveau, le serveur tranche', async () => {
    const user = userEvent.setup()
    const sent = serve(null)
    renderInGuild(<CibleEditForm guildId={TEST_GUILD.id} cible={CIBLE} onDone={() => {}} />)

    await user.clear(screen.getByLabelText('District'))
    await user.type(screen.getByLabelText('District'), 'Exemple Nord')
    await user.click(screen.getByRole('button', { name: 'Enregistrer' }))
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(sent()).toMatchObject({ district: 'Exemple Nord', tier: null })
  })
})
