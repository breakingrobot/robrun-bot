// Districts nommés : en jeu, un emplacement se lit « Fall Rock T2 · colonie 12 ». Lecture de la saisie
// (« Fall Rock T2 », ou le nom et le niveau à part) et contrôle contre le référentiel du serveur, mêmes règles
// que le bot : un district connu garde son niveau, un district nouveau le demande.

import type { DistrictView } from '@/api/types'

export const DISTRICT_NAME_MAX = 40
export const TIERS = [1, 2, 3] as const

/** « T2 ». */
export const tierLabel = (tier: number) => `T${tier}`

/** Clé de recherche : minuscules, espaces réduits (« fall rock »). */
export const districtKey = (name: string) => name.trim().split(/\s+/u).filter(Boolean).join(' ').toLowerCase()

/** « Fall Rock T2 » → nom et niveau ; un nom d'un seul mot n'est jamais pris pour un niveau. */
export const readDistrict = (raw: string): { name: string; tier: number | null } => {
  const words = raw.trim().split(/\s+/u).filter(Boolean)
  const last = words.at(-1) ?? ''
  const written = /^[Tt][1-3]$/u.test(last) && words.length > 1 ? Number(last.slice(1)) : null
  return { name: (written === null ? words : words.slice(0, -1)).join(' '), tier: written }
}

/** District du référentiel portant ce nom (casse et espaces ignorés). */
export const findDistrict = <T extends DistrictView>(name: string, known: readonly T[]): T | undefined =>
  known.find((district) => districtKey(district.name) === districtKey(name))

/** Saisie : district tapé ou choisi, niveau (`''` : non précisé). */
export type DistrictDraft = { district: string; tier: string }

export type DistrictChecked = { district: string; tier: number | null }

/** Lettres, chiffres, espaces, tirets et apostrophes : rien qui se lise comme du Markdown sur Discord. */
const NAME_CHARS = /^[\p{L}\p{N} '’-]+$/u

/**
 * Saisie → district et niveau à envoyer, ou le message. `known` : référentiel du serveur, `null` tant qu'il
 * n'est pas chargé (le niveau n'est alors pas exigé : le serveur tranche). `optional` : vide garde le district actuel.
 */
export const checkDistrict = (
  draft: DistrictDraft,
  known: readonly DistrictView[] | null,
  optional = false,
): { ok: true; value: DistrictChecked } | { ok: false; error: string } => {
  const { name, tier: written } = readDistrict(draft.district)
  const apart = draft.tier === '' ? null : Number(draft.tier)
  if (name === '') {
    if (optional && apart === null) return { ok: true, value: { district: '', tier: null } }
    return { ok: false, error: 'Indiquez le district tel qu’il s’affiche en jeu, par exemple « Fall Rock T2 ».' }
  }
  if ([...name].length > DISTRICT_NAME_MAX) {
    return { ok: false, error: `Le nom du district tient en ${DISTRICT_NAME_MAX} caractères.` }
  }
  if (!NAME_CHARS.test(name)) {
    return {
      ok: false,
      error:
        'Le nom d’un district ne contient que des lettres, des chiffres, des espaces, des tirets et des apostrophes.',
    }
  }
  if (written !== null && apart !== null && written !== apart) {
    return { ok: false, error: `Deux niveaux pour « ${name} » : gardez le bon.` }
  }
  const tier = written ?? apart
  if (known === null) return { ok: true, value: { district: name, tier } }
  const found = findDistrict(name, known)
  if (found) {
    if (tier !== null && tier !== found.tier) {
      return {
        ok: false,
        error: `${found.name} est un district ${tierLabel(found.tier)}, pas ${tierLabel(tier)} : laissez le niveau vide, ou demandez au staff de le corriger.`,
      }
    }
    return { ok: true, value: { district: found.name, tier: null } }
  }
  if (tier === null) {
    return { ok: false, error: `« ${name} » est un nouveau district : précisez son niveau (T1, T2 ou T3).` }
  }
  return { ok: true, value: { district: name, tier } }
}
