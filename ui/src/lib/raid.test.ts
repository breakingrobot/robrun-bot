import { describe, expect, it } from 'vitest'

import type { RaidAlertView } from '@/api/types'
import { alertStage, checkSpot, ESCALATION_MS } from '@/lib/raid'

const RAISED = '2026-12-05T20:00:00Z'
const at = (ms: number) => Date.parse(RAISED) + ms

const alert = (patch: Partial<RaidAlertView> = {}): RaidAlertView => ({
  id: 'a1',
  baseId: 'b1',
  teamName: 'Alpha',
  baseLabel: 'Fall Rock T2 · colonie 12',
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
  const rock = { id: 'd1', name: 'Fall Rock', tier: 2, label: 'Fall Rock T2' }

  it('envoie un district et une colonie, sans terrain', () => {
    expect(checkSpot({ district: 'fall rock', tier: '', colony: ' 12 ' }, [rock])).toStrictEqual({
      ok: true,
      value: { district: 'Fall Rock', tier: null, colony: 12 },
    })
    expect(checkSpot({ district: 'Iron Gate', tier: '1', colony: '3' }, [rock])).toStrictEqual({
      ok: true,
      value: { district: 'Iron Gate', tier: 1, colony: 3 },
    })
  })

  it('borne la colonie comme le bot et relaie les erreurs du district', () => {
    expect(checkSpot({ district: 'Fall Rock', tier: '', colony: '52' }, [rock])).toStrictEqual({
      ok: false,
      error: 'La colonie va de 1 à 51.',
    })
    expect(checkSpot({ district: 'Fall Rock', tier: '', colony: '2.5' }, [rock])).toMatchObject({ ok: false })
    expect(checkSpot({ district: 'Iron Gate', tier: '', colony: '3' }, [rock])).toMatchObject({ ok: false })
  })
})
