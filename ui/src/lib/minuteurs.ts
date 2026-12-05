// Minuteurs : durées lues comme le bot, temps restant, avancement, contrôle d'un minuteur à lancer (mêmes bornes
// que le bot).

import type { TimerCreate, TimerKind, TimerSettingUnit, TimerView } from '@/api/types'

export const NAME_MAX = 40
export const CUSTOM_MINUTES_MAX = 1440

export const KIND_EMOJI: Record<TimerKind, string> = {
  culture: '🌿',
  labo: '⚗️',
  congelateur: '🧊',
  cargo: '📦',
  coffre: '🗄️',
  blanchiment: '💸',
}

/** « 45 s », « 40 min », « 2 h », « 1 h 05 » (comme le bot). */
export const durationLabel = (seconds: number): string => {
  const total = Math.max(0, Math.round(seconds))
  const hours = Math.floor(total / 3600)
  const minutes = Math.floor((total % 3600) / 60)
  if (hours === 0) return minutes === 0 ? `${total} s` : `${minutes} min`
  return minutes === 0 ? `${hours} h` : `${hours} h ${String(minutes).padStart(2, '0')}`
}

/** Secondes avant l'échéance, arrondies au-dessus ; 0 une fois échu. */
export const remainingSeconds = (timer: TimerView, now: number): number =>
  Math.max(0, Math.ceil((Date.parse(timer.dueAt) - now) / 1000))

/** Avancement de 0 à 1. */
export const progress = (timer: TimerView, now: number): number => {
  const start = Date.parse(timer.startedAt)
  const span = Date.parse(timer.dueAt) - start
  if (span <= 0) return 1
  return Math.min(1, Math.max(0, (now - start) / span))
}

export type TimerDraft = { name: string; minutes: string }

/** Minuteur saisi → corps de la requête, ou le message à montrer. */
export const checkTimerDraft = (
  kind: TimerKind,
  draft: TimerDraft,
): { ok: true; value: TimerCreate } | { ok: false; error: string } => {
  const value: TimerCreate = { kind }
  const name = draft.name.trim()
  if ([...name].length > NAME_MAX) return { ok: false, error: `Le nom tient en ${NAME_MAX} caractères.` }
  if (name !== '') value.name = name
  const minutes = draft.minutes.trim()
  if (minutes !== '') {
    const number = /^\d+$/u.test(minutes) ? Number(minutes) : Number.NaN
    if (!(number >= 1 && number <= CUSTOM_MINUTES_MAX)) {
      return { ok: false, error: `La durée va de 1 à ${CUSTOM_MINUTES_MAX} minutes (24 h).` }
    }
    value.minutes = number
  }
  return { ok: true, value }
}

/** « 45 min » ou « 12 % ». */
export const settingValueLabel = (unit: TimerSettingUnit, value: number): string =>
  unit === 'percent' ? `${value} %` : durationLabel(value * 60)
