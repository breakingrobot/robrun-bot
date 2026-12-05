import { describe, expect, it } from 'vitest'

import type { OpView } from '@/api/types'

import { formatTime } from './format'
import {
  clock,
  countdownTarget,
  extraComing,
  missingPlaces,
  notInGame,
  opWhen,
  phaseAt,
  pickOp,
  trioRows,
} from './guerre'

const bruno = { id: '43', name: 'Bruno', avatarUrl: null }
const elodie = { id: '42', name: 'Elodie', avatarUrl: null }
const chloe = { id: '44', name: 'Chloé', avatarUrl: null }
const remi = { id: '45', name: 'Rémi', avatarUrl: null }
const zoe2 = { id: '46', name: 'Inès', avatarUrl: null }

const at = (iso: string) => Date.parse(iso)

const op = (over: Partial<OpView> = {}): OpView => ({
  id: 'op1',
  kind: 'raid',
  title: 'Raid',
  label: '💣 Raid',
  size: 6,
  startsAt: '2026-12-05T21:00:00Z',
  endsAt: '2026-12-05T22:00:00Z',
  phases: [],
  currentPhase: null,
  server: null,
  createdBy: bruno,
  messageUrl: null,
  voiceChannelId: null,
  closedAt: null,
  outcome: null,
  resultNote: null,
  responses: [],
  counts: { present: 0, retard: 0, absent: 0 },
  mine: null,
  composition: null,
  ...over,
})

const conflict = op({
  id: 'port',
  kind: 'commerce',
  label: '🏪 Conflit de commerce · Port',
  size: 3,
  startsAt: '2026-12-05T16:30:00Z',
  endsAt: '2026-12-05T17:00:00Z',
  phases: [
    { phase: 'encheres', startsAt: '2026-12-05T13:00:00Z', endsAt: '2026-12-05T15:30:00Z' },
    { phase: 'pause', startsAt: '2026-12-05T15:30:00Z', endsAt: '2026-12-05T16:30:00Z' },
    { phase: 'combat', startsAt: '2026-12-05T16:30:00Z', endsAt: '2026-12-05T17:00:00Z' },
  ],
})

describe('pickOp', () => {
  const later = op({ id: 'later', startsAt: '2026-12-06T21:00:00Z', endsAt: '2026-12-06T22:00:00Z' })

  it('suit l’op demandée tant qu’elle est ouverte', () => {
    expect(pickOp([conflict, later], at('2026-12-05T14:00:00Z'), 'later')).toStrictEqual({
      op: later,
      wantedGone: false,
    })
  })

  it('prend l’op en cours (phases comprises), sinon la prochaine', () => {
    expect(pickOp([conflict, later], at('2026-12-05T14:00:00Z')).op?.id).toBe('port')
    // Une op simple compte comme en cours dès l’ouverture du vocal, 30 minutes avant.
    const raid = op({ id: 'raid' })
    expect(pickOp([later, raid], at('2026-12-05T20:35:00Z')).op?.id).toBe('raid')
    expect(pickOp([later], at('2026-12-05T20:35:00Z')).op?.id).toBe('later')
  })

  it('garde une op dépassée mais pas close quand rien d’autre ne vient', () => {
    expect(pickOp([conflict], at('2026-12-05T19:00:00Z')).op?.id).toBe('port')
    expect(pickOp([], at('2026-12-05T19:00:00Z'))).toStrictEqual({ op: null, wantedGone: false })
  })

  it('garde l’op qui déborde, pas close, tant que la suivante n’a pas commencé (6 heures au plus)', () => {
    const raid = op({ id: 'raid' })
    expect(pickOp([raid, later], at('2026-12-05T22:30:00Z')).op?.id).toBe('raid')
    expect(pickOp([raid, later], at('2026-12-06T04:30:00Z')).op?.id).toBe('later')
  })

  it('signale une op demandée close ou inconnue et passe à la suivante', () => {
    expect(pickOp([later], at('2026-12-05T14:00:00Z'), 'port')).toStrictEqual({ op: later, wantedGone: true })
  })
})

describe('phaseAt et countdownTarget', () => {
  it('lit la phase à l’heure du client, bornes comprises au début', () => {
    expect(phaseAt(conflict.phases, at('2026-12-05T12:59:00Z'))).toBeNull()
    expect(phaseAt(conflict.phases, at('2026-12-05T15:30:00Z'))).toBe('pause')
    expect(phaseAt(conflict.phases, at('2026-12-05T17:00:00Z'))).toBeNull()
  })

  it('vise la prochaine échéance d’un conflit', () => {
    expect(countdownTarget(conflict, at('2026-12-05T12:00:00Z'))).toStrictEqual({
      label: 'Enchères dans',
      at: at('2026-12-05T13:00:00Z'),
    })
    expect(countdownTarget(conflict, at('2026-12-05T14:00:00Z')).label).toBe('Fin des enchères dans')
    expect(countdownTarget(conflict, at('2026-12-05T16:00:00Z'))).toStrictEqual({
      label: 'Combat dans',
      at: at('2026-12-05T16:30:00Z'),
    })
    expect(countdownTarget(conflict, at('2026-12-05T16:40:00Z')).label).toBe('Fin du combat dans')
  })

  it('annonce la fin du combat et les revendications d’un district', () => {
    expect(countdownTarget(conflict, at('2026-12-05T17:10:00Z'))).toStrictEqual({ label: 'Combat terminé', at: null })
    const district = { ...conflict, kind: 'district' as const }
    expect(countdownTarget(district, at('2026-12-05T12:00:00Z')).label).toBe('Revendications dans')
  })

  it('vise le début puis la fin prévue d’une op simple', () => {
    const raid = op()
    expect(countdownTarget(raid, at('2026-12-05T20:00:00Z'))).toStrictEqual({
      label: 'Début dans',
      at: at('2026-12-05T21:00:00Z'),
    })
    expect(countdownTarget(raid, at('2026-12-05T21:10:00Z')).label).toBe('Fin prévue dans')
    expect(countdownTarget(raid, at('2026-12-05T22:10:00Z'))).toStrictEqual({ label: 'Fin prévue dépassée', at: null })
  })
})

describe('clock', () => {
  it('affiche des chiffres lisibles de loin', () => {
    expect(clock(65_000)).toBe('01:05')
    expect(clock(3_725_000)).toBe('1:02:05')
    expect(clock(26 * 3_600_000)).toBe('26:00:00')
    expect(clock(-5000)).toBe('00:00')
    // Seconde entamée : comptée, l’affichage tombe à 00:00 à l’échéance.
    expect(clock(1500)).toBe('00:02')
  })
})

describe('trioRows et places manquantes', () => {
  const composed = op({
    size: 6,
    responses: [
      { member: bruno, status: 'present', fromAbsence: false, respondedAt: '2026-12-05T10:00:00Z' },
      { member: elodie, status: 'retard', fromAbsence: false, respondedAt: '2026-12-05T10:01:00Z' },
      { member: chloe, status: 'absent', fromAbsence: false, respondedAt: '2026-12-05T10:02:00Z' },
      { member: remi, status: 'retard', fromAbsence: false, respondedAt: '2026-12-05T10:03:00Z' },
      { member: zoe2, status: 'present', fromAbsence: false, respondedAt: '2026-12-05T10:04:00Z' },
    ],
    counts: { present: 2, retard: 2, absent: 1 },
    composition: {
      neededTrios: 2,
      completeTrios: 0,
      free: [zoe2],
      teams: [
        {
          teamId: 't1',
          name: 'Alpha',
          titulaires: [
            { member: bruno, status: 'present' },
            { member: elodie, status: 'retard' },
            { member: chloe, status: 'absent' },
          ],
          fill: [remi],
          missing: 0,
          suggested: [],
          absent: false,
        },
        {
          teamId: 't2',
          name: 'Bravo',
          titulaires: [{ member: { id: '50', name: 'Zoé', avatarUrl: null }, status: null }],
          fill: [],
          missing: 3,
          suggested: [],
          absent: true,
        },
      ],
    },
  })

  it('liste qui vient dans chaque trio, retards des remplaçants compris, et ses places libres', () => {
    expect(trioRows(composed)).toStrictEqual([
      {
        teamId: 't1',
        name: 'Alpha',
        coming: [
          { member: bruno, late: false },
          { member: elodie, late: true },
          { member: remi, late: true },
        ],
        missing: 0,
        suggested: [],
        absent: false,
      },
      { teamId: 't2', name: 'Bravo', coming: [], missing: 3, suggested: [], absent: true },
    ])
    expect(trioRows({ ...composed, composition: null })).toStrictEqual([])
  })

  it('garde ceux qui viennent sans place dans un trio', () => {
    expect(extraComing(composed)).toStrictEqual([{ member: zoe2, late: false }])
    expect(extraComing({ ...composed, composition: null })).toStrictEqual([])
  })

  it('compte les places manquantes sur l’effectif visé', () => {
    expect(missingPlaces(composed)).toBe(2)
    expect(missingPlaces({ ...composed, size: 2 })).toBe(0)
    expect(missingPlaces({ ...composed, size: null })).toBeNull()
  })

  it('repère qui vient sans être en jeu', () => {
    expect(notInGame(composed, new Set(['43']))).toStrictEqual([elodie, remi, zoe2])
  })
})

describe('opWhen', () => {
  it('donne l’heure seule le jour même, sinon le jour aussi (fuseau du navigateur, comme le reste du site)', () => {
    expect(opWhen('2026-12-05T12:00:00Z', at('2026-12-05T11:00:00Z'))).toBe(formatTime('2026-12-05T12:00:00Z'))
    expect(opWhen('2026-12-08T12:00:00Z', at('2026-12-05T11:00:00Z'))).toBe(
      `mar. 8 déc. · ${formatTime('2026-12-08T12:00:00Z')}`,
    )
  })
})
