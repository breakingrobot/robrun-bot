// Braquages : rentabilité affichée, « Lancer en op » crée une op de braquage au nom du braquage.

import { screen, within } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import type { FicheView } from '@/api/types'
import { HeistsSection } from '@/pages/encyclopedie/HeistsSection'
import { jsonResponse, renderInGuild, TEST_GUILD } from '@/test/render'

const BANK: FicheView = {
  id: 'f1',
  kind: 'braquage',
  name: 'Looty Bay Bank',
  price: 424_000,
  durationSeconds: 378,
  material: ['ID Card', 'Drill', 'Mini Drill'],
  gives: null,
  url: null,
  notes: null,
  source: 'Relevé communautaire',
  checkedOn: '2026-11-20',
  updatedBy: null,
  updatedAt: '2026-11-20T12:00:00Z',
}

describe('braquages', () => {
  it('montre butin, temps, matériel et rentabilité', () => {
    renderInGuild(<HeistsSection guildId={TEST_GUILD.id} fiches={[BANK]} canEdit={false} canLaunchOp={false} />)
    const card = screen.getByRole('listitem')
    expect(within(card).getByText('Looty Bay Bank')).toBeVisible()
    expect(card).toHaveTextContent(/424 000 \$.*6 min 18 s/u)
    expect(card).toHaveTextContent('ID Card · Drill · Mini Drill')
    expect(card).toHaveTextContent('67 301 $ / min')
    expect(screen.queryByRole('button', { name: /Lancer en op/u })).toBeNull()
  })

  it('« Lancer en op » crée une op de braquage', async () => {
    const user = userEvent.setup()
    const fetchMock = vi.fn<typeof fetch>((input) =>
      String(input).endsWith('/ops') && !String(input).includes('ops?')
        ? jsonResponse({ id: 'op1', label: 'Looty Bay Bank' }, 201)
        : jsonResponse({ cycles: [], kinds: [], maxSize: 30, upcoming: [], past: [] }),
    )
    vi.stubGlobal('fetch', fetchMock)
    renderInGuild(<HeistsSection guildId={TEST_GUILD.id} fiches={[BANK]} canEdit={false} canLaunchOp />)

    await user.click(screen.getByRole('button', { name: /Lancer en op/u }))
    expect(screen.getByLabelText('Titre')).toHaveValue('Looty Bay Bank')
    await user.type(screen.getByLabelText('Titre'), ' (nuit)')
    await user.type(screen.getByLabelText('Heure de début'), '21:00')
    await user.click(screen.getByRole('button', { name: 'Créer l’op' }))

    const post = fetchMock.mock.calls.find(([, init]) => init?.method === 'POST')
    expect(post).toBeDefined()
    expect(JSON.parse(String(post?.[1]?.body))).toMatchObject({
      kind: 'braquage',
      title: 'Looty Bay Bank (nuit)',
      time: '21:00',
    })
  })
})
