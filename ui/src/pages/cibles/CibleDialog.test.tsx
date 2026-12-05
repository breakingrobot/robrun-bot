// Fiche d'une cible : le statut se change avec le droit de corriger (auteur ou `cible.gerer`), la conversion en
// op seulement pour un membre du clan avec `op.creer`, tant que la cible n'est pas close au wipe.

import { screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'

import type { CibleView } from '@/api/types'
import { CibleDialog } from '@/pages/cibles/CibleDialog'
import { renderInGuild, TEST_GUILD } from '@/test/render'

const elodie = { id: '42', name: 'Elodie', avatarUrl: null }

const CIBLE: CibleView = {
  id: 'c1',
  name: 'Entrepôt',
  district: { id: 'd1', name: 'Fall Rock', tier: 2, label: 'Fall Rock T2' },
  colony: 12,
  clan: '[KRA]',
  notes: 'Tourelles au nord',
  label: 'Fall Rock T2 · colonie 12',
  status: 'reperee',
  serverId: 'EU-0 1810',
  captures: [1, 2],
  votes: 2,
  mine: false,
  opId: null,
  threadUrl: null,
  createdBy: elodie,
  createdAt: '2026-12-02T10:00:00Z',
  updatedBy: elodie,
  updatedAt: '2026-12-02T10:00:00Z',
  closedAt: null,
  canEdit: false,
}

type Rights = { cible?: Partial<CibleView>; canAct?: boolean; canCreateOp?: boolean }

const show = ({ cible = {}, canAct = true, canCreateOp = true }: Rights = {}) =>
  renderInGuild(
    <CibleDialog
      guildId={TEST_GUILD.id}
      cible={{ ...CIBLE, ...cible }}
      canAct={canAct}
      canCreateOp={canCreateOp}
      onClose={() => {}}
    />,
  )

const statusMenu = () => screen.queryByRole('combobox', { name: 'Statut de la cible' })
const opForm = () => screen.queryByRole('form', { name: 'Planifier une op de raid' })

describe('fiche d’une cible de raid', () => {
  it('montre les captures, le clan et les notes', () => {
    show()
    expect(screen.getByRole('dialog', { name: /Entrepôt/u })).toBeVisible()
    expect(screen.getAllByRole('img', { name: /Capture \d de Entrepôt/u })).toHaveLength(2)
    expect(screen.getByText('Tourelles au nord')).toBeVisible()
  })

  it('le statut et la correction sont réservés à qui peut corriger la fiche', () => {
    show({ cible: { canEdit: false } })
    expect(statusMenu()).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Modifier la fiche/u })).not.toBeInTheDocument()
  })

  it('l’auteur ou le staff change le statut et corrige la fiche', () => {
    show({ cible: { canEdit: true } })
    expect(statusMenu()).toBeVisible()
    expect(screen.getByRole('button', { name: /Modifier la fiche/u })).toBeVisible()
  })

  it('l’op de raid se crée par un membre du clan avec op.creer, sur une cible ouverte', () => {
    show()
    expect(opForm()).toBeVisible()
  })

  it.each<[string, Rights]>([
    ['sans op.creer', { canCreateOp: false }],
    ['hors du clan', { canAct: false }],
    ['close au wipe', { cible: { closedAt: '2026-12-08T17:00:00Z' } }],
  ])('pas d’op de raid %s', (_, rights) => {
    show(rights)
    expect(opForm()).not.toBeInTheDocument()
  })
})
