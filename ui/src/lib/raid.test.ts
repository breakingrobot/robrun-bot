import { describe, expect, it } from 'vitest'

import type { RaidAlertView } from '@/api/types'
import { alertStage, checkSpot, ESCALATION_MS } from '@/lib/raid'

const RAISED = '2026-12-05T20:00:00Z'
const at = (ms: number) => Date.parse(RAISED) + ms

const alert = (patch: Partial<RaidAlertView> = {}): RaidAlertView => ({
  id: 'a1',
  baseId: 'b1',
  teamName: 'Alpha',
  baseLabel: 'District 3 · colonie 12 · terrain 7B',
  raisedBy: { id: '44', name: 'Chloé', avatarUrl: null },
  raisedAt: RAISED,
  warnedCount: 2,
  escalatedAt: null,
  voiceChannelId: null,
  messageUrl: null,
  responders: [],
  mine: false,
  canClose: false,
  closedAt: null,
  closedBy: null,
  outcome: null,
  attacker: null,
  ...patch,
})

describe('alertStage', () => {
  it("compte la minute avant l'appel au rôle tant que personne n'arrive", () => {
    expect(alertStage(alert(), at(15_000))).toStrictEqual({ kind: 'warned', warned: 2, callIn: 45 })
    expect(alertStage(alert(), at(ESCALATION_MS + 5000))).toStrictEqual({ kind: 'warned', warned: 2, callIn: 0 })
  })

  it("s'arrête dès qu'un défenseur arrive ou que le rôle est appelé", () => {
    const bruno = { id: '43', name: 'Bruno', avatarUrl: null }
    expect(alertStage(alert({ responders: [bruno] }), at(10_000))).toStrictEqual({ kind: 'answered' })
    expect(alertStage(alert({ escalatedAt: RAISED, warnedCount: 0 }), at(1000))).toStrictEqual({ kind: 'called' })
  })

  it("une alerte close n'a plus d'étape", () => {
    expect(alertStage(alert({ closedAt: RAISED }), at(1000))).toStrictEqual({ kind: 'closed' })
  })
})

describe('checkSpot', () => {
  it('borne district, colonie et terrain comme le bot', () => {
    expect(checkSpot({ district: '3', colony: '12', plot: ' 7B ' })).toStrictEqual({
      ok: true,
      value: { district: 3, colony: 12, plot: '7B' },
    })
    expect(checkSpot({ district: '11', colony: '12', plot: '7' })).toStrictEqual({
      ok: false,
      error: 'Le district va de 1 à 10.',
    })
    expect(checkSpot({ district: '3', colony: '0', plot: '7' })).toMatchObject({ ok: false })
    expect(checkSpot({ district: '3', colony: '2.5', plot: '7' })).toMatchObject({ ok: false })
    expect(checkSpot({ district: '3', colony: '12', plot: '  ' })).toStrictEqual({
      ok: false,
      error: 'Indiquez le numéro de terrain.',
    })
  })
})
