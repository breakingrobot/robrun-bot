// Cibles de raid : libellés des statuts, tri de la galerie (cibles du cycle ou archives du wipe), contrôle de la
// saisie avant envoi (mêmes bornes que le bot).

import type { CibleInput, CibleStatus, CibleView } from '@/api/types'
import { COLONIES, DISTRICTS, PLOT_MAX } from '@/lib/raid'

export const NAME_MAX = 60
export const CLAN_MAX = 60
export const NOTES_MAX = 1000

export const STATUS_LABELS: Record<CibleStatus, string> = {
  reperee: 'Repérée',
  planifiee: 'Planifiée',
  raidee: 'Raidée',
  vide: 'Vide',
}

export const STATUS_ORDER: readonly CibleStatus[] = ['reperee', 'planifiee', 'raidee', 'vide']

/** `ouvertes` : cibles des cycles en cours ; `archives` : closes au wipe. */
export type CiblesEtat = 'ouvertes' | 'archives'

export type CiblesFilter = { etat: CiblesEtat; statut?: CibleStatus | undefined }

export const filterCibles = (cibles: readonly CibleView[], filter: CiblesFilter): CibleView[] =>
  cibles.filter(
    (cible) =>
      (filter.etat === 'archives') === (cible.closedAt !== null) &&
      (filter.statut === undefined || cible.status === filter.statut),
  )

export type CibleDraft = { name: string; district: string; colony: string; plot: string; clan: string; notes: string }

const whole = (value: string, max: number): number | null => {
  const text = value.trim()
  if (!/^\d+$/u.test(text)) return null
  const number = Number(text)
  return number >= 1 && number <= max ? number : null
}

const length = (text: string) => [...text].length

/** Saisie → corps de la requête, ou le message à montrer. */
export const checkCible = (draft: CibleDraft): { ok: true; value: CibleInput } | { ok: false; error: string } => {
  const name = draft.name.trim()
  if (name === '' || length(name) > NAME_MAX) {
    return { ok: false, error: `Donnez un nom à la cible (${NAME_MAX} caractères au plus).` }
  }
  const district = whole(draft.district, DISTRICTS)
  if (district === null) return { ok: false, error: `Le district va de 1 à ${DISTRICTS}.` }
  const colony = whole(draft.colony, COLONIES)
  if (colony === null) return { ok: false, error: `La colonie va de 1 à ${COLONIES}.` }
  const [plot, clan, notes] = [draft.plot.trim(), draft.clan.trim(), draft.notes.trim()]
  if (length(plot) > PLOT_MAX) return { ok: false, error: `Le terrain tient en ${PLOT_MAX} caractères.` }
  if (length(clan) > CLAN_MAX) return { ok: false, error: `Le clan tient en ${CLAN_MAX} caractères.` }
  if (length(notes) > NOTES_MAX) return { ok: false, error: `Les notes tiennent en ${NOTES_MAX} caractères.` }
  return { ok: true, value: { name, district, colony, plot, clan, notes } }
}
