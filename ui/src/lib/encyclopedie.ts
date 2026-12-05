// Calculateurs de l'encyclopédie (mêmes règles que le bot, src/modules/encyclopedie/mod.rs) et lecture du
// formulaire de fiche. Le barème vient de l'API : rien n'est figé ici.

import type { FicheInput, FicheKind, FicheView } from '@/api/types'

export const FICHE_KINDS: { kind: FicheKind; label: string; plural: string }[] = [
  { kind: 'braquage', label: 'Braquage', plural: 'Braquages' },
  { kind: 'objet', label: 'Objet', plural: 'Revente' },
  { kind: 'troc', label: 'Troc de Lenny', plural: 'Trocs de Lenny' },
  { kind: 'cle', label: 'Clé', plural: 'Clés' },
  { kind: 'carte', label: 'Carte', plural: 'Cartes' },
]

export const kindLabel = (kind: FicheKind): string => FICHE_KINDS.find((k) => k.kind === kind)?.label ?? kind

/** Multiplicateur (en %) d'un niveau de notoriété, borné de 1 à 5. */
export const levelPercent = (percents: number[], level: number): number =>
  percents[Math.min(Math.max(Math.round(level), 1), percents.length) - 1] ?? 100

const lineValue = (price: number, quantity: number, percent: number) =>
  Math.floor((Math.max(0, price) * Math.max(0, quantity) * percent + 50) / 100)

/** Valeur d'un sac : chaque ligne au multiplicateur, arrondie à l'unité ; `unknown` : lignes sans prix. */
export const bagTotal = (lines: { price: number | null; quantity: number }[], percent: number) => {
  const known = lines.filter((line) => line.price !== null)
  return {
    total: known.reduce((sum, line) => sum + lineValue(line.price ?? 0, line.quantity, percent), 0),
    unknown: lines.length - known.length,
  }
}

/** Années de prison pour l'argent détenu au wipe, et ce qui manque pour la suivante (`null` : plafond). */
export const jail = (money: number, yearCost: number, yearsMax: number) => {
  const held = Math.max(0, money)
  const years = Math.min(Math.floor(held / yearCost), yearsMax)
  return { years, nextYearIn: years < yearsMax ? yearCost - (held % yearCost) : null }
}

/** Défense d'un bâtiment : valeur nue plus les fusibles posés (nombre de I, II, III). */
export const defenseTotal = (base: number, fuses: number[], fuseValues: number[]): number =>
  Math.max(0, base) + fuses.reduce((sum, count, index) => sum + Math.max(0, count) * (fuseValues[index] ?? 0), 0)

export type DecoderPlan = { counts: [number, number, number]; removed: number; seconds: number }

const ceilDiv = (left: number, value: number) => Math.ceil(Math.max(0, left) / Math.max(1, value))

/** Défense au-delà de laquelle le calcul est refusé (comme le bot). */
export const DEFENSE_MAX = 2000

/**
 * Le moins de décodeurs possible pour retirer `defense`, parmi ceux qu'on a (palier à `null` : sans limite) ;
 * à nombre égal, le moins de défense perdue puis les décodeurs les plus faibles. `null` si ça ne suffit pas
 * ou au-delà de `DEFENSE_MAX`.
 */
export const decoderPlan = (
  defense: number,
  available: (number | null)[],
  values: number[],
  seconds: number,
): DecoderPlan | null => {
  if (defense > DEFENSE_MAX) return null
  const [v1 = 1, v2 = 3, v3 = 5] = values
  const target = Math.max(0, defense)
  const cap = (tier: number, value: number) => {
    const owned = available[tier] ?? null
    return owned === null ? ceilDiv(target, value) : Math.min(Math.max(0, owned), ceilDiv(target, value))
  }
  let best: DecoderPlan | null = null
  const key = (p: DecoderPlan) => [p.counts[0] + p.counts[1] + p.counts[2], p.removed, p.counts[2], p.counts[1]]
  const better = (a: DecoderPlan, b: DecoderPlan) => {
    const [ka, kb] = [key(a), key(b)]
    const index = ka.findIndex((value, i) => value !== kb[i])
    return index !== -1 && (ka[index] ?? 0) < (kb[index] ?? 0)
  }
  for (let c3 = 0; c3 <= cap(2, v3); c3++) {
    for (let c2 = 0; c2 <= cap(1, v2); c2++) {
      const c1 = ceilDiv(target - c3 * v3 - c2 * v2, v1)
      if (c1 > cap(0, v1)) continue
      const plan: DecoderPlan = {
        counts: [c1, c2, c3],
        removed: c1 * v1 + c2 * v2 + c3 * v3,
        seconds: (c1 + c2 + c3) * seconds,
      }
      if (!best || better(plan, best)) best = plan
    }
  }
  return best
}

/** Minutes pour blanchir un montant (minute entamée comptée) ; `null` sans débit. */
export const launderingMinutes = (amount: number, perHour: number): number | null =>
  perHour > 0 ? Math.ceil((Math.max(0, amount) * 60) / perHour) : null

/** Argent blanchi en `minutes`. */
export const launderedIn = (minutes: number, perHour: number): number =>
  Math.floor((Math.max(0, minutes) * Math.max(0, perHour)) / 60)

/** Dollars par minute pour le groupe et part de chacun ; `null` sans butin ou durée connus. */
export const profit = (loot: number | null, seconds: number | null, players: number) => {
  if (loot === null || seconds === null || seconds <= 0) return null
  const group = Math.min(Math.max(Math.round(players), 1), 3)
  return { perMinute: Math.floor((loot * 60) / seconds), perPlayer: Math.floor(loot / group) }
}

/** Braquages connus classés par dollars par minute. */
export const rankHeists = (fiches: FicheView[], players: number) =>
  fiches
    .filter((fiche) => fiche.kind === 'braquage')
    .flatMap((fiche) => {
      const gain = profit(fiche.price, fiche.durationSeconds, players)
      return gain ? [{ fiche, ...gain }] : []
    })
    .toSorted((a, b) => b.perMinute - a.perMinute || a.fiche.name.localeCompare(b.fiche.name, 'fr'))

/** Braquages dont le matériel cite `name` (clé ou outil). */
export const heistsUsing = (fiches: FicheView[], name: string): string[] =>
  fiches
    .filter((f) => f.kind === 'braquage' && f.material.some((m) => m.toLowerCase() === name.toLowerCase()))
    .map((f) => f.name)

/** « 6 min 18 s », « 45 s », « 1 h 05 min » (comme le bot). */
export const heistDuration = (seconds: number): string => {
  const [hours, minutes, secs] = [Math.floor(seconds / 3600), Math.floor((seconds % 3600) / 60), seconds % 60]
  if (hours > 0) return `${hours} h ${String(minutes).padStart(2, '0')} min`
  if (minutes > 0) return `${minutes} min ${String(secs).padStart(2, '0')} s`
  return `${secs} s`
}

/** Matériel saisi : une ligne ou une virgule par objet. */
export const parseMaterial = (text: string): string[] =>
  text
    .split(/[\n,]/u)
    .map((item) => item.trim())
    .filter(Boolean)

export type FicheForm = {
  kind: FicheKind
  name: string
  price: string
  /** « 378 », « 6:18 » ou vide. */
  duration: string
  material: string
  gives: string
  url: string
  notes: string
  source: string
}

export type FicheFormErrors = Partial<Record<'name' | 'price' | 'duration' | 'url', string>>

const optional = (value: string) => value.trim() || null

const readDuration = (raw: string): number | null | undefined => {
  const text = raw.trim()
  if (!text) return null
  const parts = /^(?:(?<min>\d{1,3}):)?(?<sec>\d{1,5})$/u.exec(text)?.groups
  if (!parts) return undefined
  const seconds = Number(parts['min'] ?? 0) * 60 + Number(parts['sec'])
  return seconds > 0 && seconds <= 86_400 ? seconds : undefined
}

/** Formulaire → saisie pour l'API ; seul le nom est obligatoire (et le lien d'une carte). */
export const readFicheForm = (
  form: FicheForm,
): { ok: true; input: FicheInput } | { ok: false; errors: FicheFormErrors } => {
  const errors: FicheFormErrors = {}
  const name = form.name.trim()
  if (!name) errors.name = 'Indiquez le nom.'
  const priceText = form.price.replaceAll(/\s/gu, '')
  const price = priceText ? Number(priceText) : null
  if (price !== null && (!Number.isInteger(price) || price < 0)) errors.price = 'Montant en dollars, sans virgule.'
  const durationSeconds = readDuration(form.duration)
  if (durationSeconds === undefined) errors.duration = 'Secondes (378) ou minutes:secondes (6:18).'
  const url = optional(form.url)
  if (url !== null && !/^https?:\/\//u.test(url)) errors.url = 'Lien en https://.'
  if (form.kind === 'carte' && url === null) errors.url = 'Une carte a besoin de son lien.'
  if (Object.keys(errors).length > 0) return { ok: false, errors }
  return {
    ok: true,
    input: {
      kind: form.kind,
      name,
      price,
      durationSeconds: durationSeconds ?? null,
      material: parseMaterial(form.material),
      gives: optional(form.gives),
      url,
      notes: optional(form.notes),
      source: optional(form.source),
    },
  }
}

/** Fiche → formulaire (correction), vide pour une nouvelle fiche. */
export const ficheForm = (kind: FicheKind, fiche?: FicheView): FicheForm => ({
  kind: fiche?.kind ?? kind,
  name: fiche?.name ?? '',
  price: fiche?.price?.toString() ?? '',
  duration: fiche?.durationSeconds
    ? `${Math.floor(fiche.durationSeconds / 60)}:${String(fiche.durationSeconds % 60).padStart(2, '0')}`
    : '',
  material: fiche?.material.join('\n') ?? '',
  gives: fiche?.gives ?? '',
  url: fiche?.url ?? '',
  notes: fiche?.notes ?? '',
  source: fiche?.source ?? '',
})
