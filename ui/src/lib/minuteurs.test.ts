import { describe, expect, it } from 'vitest'

import type { TimerView } from '@/api/types'
import { checkTimerDraft, durationLabel, progress, remainingSeconds, settingValueLabel } from '@/lib/minuteurs'

const timer = (startedAt: string, dueAt: string, seconds: number): TimerView => ({
  id: 't1',
  kind: 'culture',
  name: 'Culture',
  owner: { id: '42', name: 'Elodie', avatarUrl: null },
  seconds,
  custom: false,
  startedAt,
  dueAt,
  finishedAt: null,
  mine: true,
})

const at = (iso: string) => Date.parse(iso)

describe('minuteurs', () => {
  it('lit les durées comme le bot', () => {
    expect(durationLabel(45)).toBe('45 s')
    expect(durationLabel(2400)).toBe('40 min')
    expect(durationLabel(7200)).toBe('2 h')
    expect(durationLabel(3900)).toBe('1 h 05')
    expect(durationLabel(-5)).toBe('0 s')
  })

  it('compte le temps restant et l’avancement', () => {
    const culture = timer('2026-12-05T20:00:00Z', '2026-12-05T20:40:00Z', 2400)
    const left = ['20:30:00', '20:39:59.500', '21:00:00'].map((t) => remainingSeconds(culture, at(`2026-12-05T${t}Z`)))
    expect(left).toStrictEqual([600, 1, 0])
    const done = ['20:10:00', '19:00:00', '22:00:00'].map((t) => progress(culture, at(`2026-12-05T${t}Z`)))
    expect(done).toStrictEqual([0.25, 0, 1])
  })

  it('vérifie le nom et la durée avant l’envoi', () => {
    expect(checkTimerDraft('labo', { name: '  ', minutes: '' })).toStrictEqual({ ok: true, value: { kind: 'labo' } })
    expect(checkTimerDraft('culture', { name: ' Nord ', minutes: '90' })).toStrictEqual({
      ok: true,
      value: { kind: 'culture', name: 'Nord', minutes: 90 },
    })
    expect(checkTimerDraft('culture', { name: 'x'.repeat(41), minutes: '' })).toStrictEqual({
      ok: false,
      error: 'Le nom tient en 40 caractères.',
    })
    for (const minutes of ['0', '1441', '1,5', 'abc']) {
      expect(checkTimerDraft('culture', { name: '', minutes })).toStrictEqual({
        ok: false,
        error: 'La durée va de 1 à 1440 minutes (24 h).',
      })
    }
  })

  it('affiche un réglage dans son unité', () => {
    expect(settingValueLabel('minutes', 45)).toBe('45 min')
    expect(settingValueLabel('minutes', 60)).toBe('1 h')
    expect(settingValueLabel('percent', 12)).toBe('12 %')
  })
})
