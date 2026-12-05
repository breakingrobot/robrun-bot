// Revente : le sac s'additionne au multiplicateur de la notoriété choisie ; un prix inconnu est signalé.

import { screen } from '@testing-library/react'
import { userEvent } from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'

import type { BaremeView, FicheView } from '@/api/types'
import { ResaleSection } from '@/pages/encyclopedie/ResaleSection'
import { renderInGuild, TEST_GUILD } from '@/test/render'

const item = (id: string, name: string, price: number | null): FicheView => ({
  id,
  kind: 'objet',
  name,
  price,
  durationSeconds: null,
  material: [],
  gives: null,
  url: null,
  notes: null,
  source: null,
  checkedOn: '2026-12-04',
  updatedBy: null,
  updatedAt: '2026-12-04T12:00:00Z',
})

const BAREME: BaremeView = {
  stolenPercent: [100, 110, 120, 135, 150],
  cargoPercent: [100, 105, 110, 115, 125],
  launderingPerHour: 162_000,
  decoders: [1, 3, 5],
  fuses: [1, 3, 5],
  decoderSeconds: 12,
  jailYearCost: 500_000,
  jailYearsMax: 40,
  checkedOn: '2026-12-04',
  updatedBy: null,
  updatedAt: '2026-12-04T12:00:00Z',
}

describe('revente et calculateur de sac', () => {
  it('additionne le sac selon la notoriété', async () => {
    const user = userEvent.setup()
    const bank = { ...item('b1', 'Looty Bay Bank', 424_000), kind: 'braquage' as const, material: ['Drill'] }
    const fiches = [item('o1', 'Montre', 1000), item('o2', 'Drill', null), bank]
    renderInGuild(<ResaleSection guildId={TEST_GUILD.id} fiches={fiches} bareme={BAREME} canEdit={false} />)
    expect(screen.getByText('Sac vide : indiquez des quantités.')).toBeVisible()
    expect(screen.getByText(/Sert pour : Looty Bay Bank/u)).toBeVisible()

    await user.clear(screen.getByLabelText('Quantité de Montre'))
    await user.type(screen.getByLabelText('Quantité de Montre'), '3')
    expect(screen.getByTestId('bag-total')).toHaveTextContent('3 000 $')

    await user.click(screen.getByRole('radio', { name: 'Niveau 4' }))
    expect(screen.getByTestId('bag-total')).toHaveTextContent('4 050 $')

    await user.type(screen.getByLabelText('Quantité de Drill'), '1')
    expect(screen.getByText(/1 objet sans prix connu/u)).toBeVisible()
  })
})
