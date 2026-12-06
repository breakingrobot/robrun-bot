// Cibles de raid : libellés des statuts, tri de la galerie (cibles du cycle ou archives du wipe), contrôle de la
// saisie avant envoi (mêmes règles que le bot : district nommé avec son niveau, colonie, pas de terrain).

import type { CibleInput, CibleStatus, CibleView, DistrictView } from '@/api/types'
import { checkDistrict } from '@/lib/districts'
import { COLONY_ERROR, readColony } from '@/lib/raid'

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

export type CibleDraft = { name: string; district: string; tier: string; colony: string; clan: string; notes: string }

const length = (text: string) => [...text].length

/** Saisie → corps de la requête, ou le message à montrer. District vide : celui de la fiche reste. */
export const checkCible = (
  draft: CibleDraft,
  known: readonly DistrictView[] | null,
): { ok: true; value: CibleInput } | { ok: false; error: string } => {
  const name = draft.name.trim()
  if (name === '' || length(name) > NAME_MAX) {
    return { ok: false, error: `Donnez un nom à la cible (${NAME_MAX} caractères au plus).` }
  }
  const district = checkDistrict(draft, known, true)
  if (!district.ok) return district
  const colony = readColony(draft.colony)
  if (colony === null) return { ok: false, error: COLONY_ERROR }
  const [clan, notes] = [draft.clan.trim(), draft.notes.trim()]
  if (length(clan) > CLAN_MAX) return { ok: false, error: `Le clan tient en ${CLAN_MAX} caractères.` }
  if (length(notes) > NOTES_MAX) return { ok: false, error: `Les notes tiennent en ${NOTES_MAX} caractères.` }
  return { ok: true, value: { name, ...district.value, colony, clan, notes } }
}
