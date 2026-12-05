// Recherche de mates : places restantes, état d'une recherche (temps restant, raison de la clôture), contrôle
// d'une recherche avant envoi (mêmes bornes que le bot), abonnements cochés.

import type { MatesActivity, MatesSearchCreate, MatesSearchView } from '@/api/types'

/** Précision libre d'une recherche. */
export const NOTE_MAX = 100

export const placesLeft = (search: Pick<MatesSearchView, 'size' | 'members'>): number =>
  Math.max(0, search.size - search.members.length)

export type SearchState =
  /** Places à prendre ; la recherche se termine dans `minutes` minutes. */
  { kind: 'open'; left: number; minutes: number } | { kind: 'complete' } | { kind: 'closed'; reason: string }

export const searchState = (search: MatesSearchView, now: number): SearchState => {
  if (search.closedAt !== null) {
    if (search.closedBy) return { kind: 'closed', reason: `Close par ${search.closedBy.name}` }
    return { kind: 'closed', reason: search.filledAt === null ? 'Personne n’est venu à temps' : 'Groupe formé' }
  }
  if (search.filledAt !== null) return { kind: 'complete' }
  const minutes = Math.max(0, Math.ceil((Date.parse(search.expiresAt) - now) / 60_000))
  return { kind: 'open', left: placesLeft(search), minutes }
}

export type SearchDraft = { activity: string; size: string; note: string }

/** Recherche saisie → corps de la requête, ou le message à montrer. Taille vide : celle de l'activité. */
export const checkSearch = (
  draft: SearchDraft,
  activities: readonly MatesActivity[],
  min: number,
  max: number,
): { ok: true; value: MatesSearchCreate } | { ok: false; error: string } => {
  if (!activities.some((activity) => activity.code === draft.activity)) {
    return { ok: false, error: 'Choisissez une activité.' }
  }
  let size: number | null = null
  if (draft.size.trim() !== '') {
    size = Number(draft.size)
    if (!Number.isInteger(size) || size < min || size > max) {
      return { ok: false, error: `Un groupe compte ${min} ou ${max} joueurs.` }
    }
  }
  const note = draft.note.trim()
  if ([...note].length > NOTE_MAX) return { ok: false, error: `La précision tient en ${NOTE_MAX} caractères.` }
  return { ok: true, value: { activity: draft.activity, size, note: note || null } }
}

/** Coche ou décoche une activité ; la liste reste triée. */
export const toggleCode = (codes: readonly string[], code: string): string[] =>
  codes.includes(code) ? codes.filter((item) => item !== code) : [...codes, code].toSorted()
