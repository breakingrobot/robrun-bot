// Clans adverses : libellés des statuts et des issues, contrôle des saisies avant envoi (mêmes bornes que le bot),
// filtre de la liste.

import type { ClanClashSource, ClanOutcome, ClanStatus, ClanSummaryView, ClanTally } from '@/api/types'
import { matchesQuery } from '@/lib/text'

export const NAME_MAX = 40
export const TAG_MIN = 2
export const TAG_MAX = 8
export const NOTE_MAX = 1000
export const CLASH_NOTE_MAX = 200

export const STATUS_LABELS: Record<ClanStatus, string> = {
  allie: 'Allié',
  treve: 'Trêve',
  neutre: 'Neutre',
  hostile: 'Hostile',
}

/** Ordre d'affichage : les menaces d'abord. */
export const STATUS_ORDER: readonly ClanStatus[] = ['hostile', 'treve', 'neutre', 'allie']

export const OUTCOME_LABELS: Record<ClanOutcome, string> = {
  victoire: 'Victoire',
  defaite: 'Défaite',
  nul: 'Match nul',
}

export const OUTCOME_ORDER: readonly ClanOutcome[] = ['victoire', 'defaite', 'nul']

export const SOURCE_LABELS: Record<ClanClashSource, string> = {
  manuel: 'Noté par le staff',
  alerte: 'Alerte raid',
  op: 'Op',
}

export const isStatus = (value: string): value is ClanStatus => STATUS_ORDER.some((status) => status === value)
export const isOutcome = (value: string): value is ClanOutcome => OUTCOME_ORDER.some((outcome) => outcome === value)

/** « [KRA] Les Krakens », ou le nom seul. */
export const clanLabel = ({ name, tag }: { name: string; tag: string | null }): string =>
  tag ? `[${tag}] ${name}` : name

type Checked<T> = { ok: true; value: T } | { ok: false; error: string }

/** Nom et tag saisis → corps de la requête, ou le message à montrer. */
export const checkClan = (draft: { name: string; tag: string }): Checked<{ name: string; tag: string | null }> => {
  const name = draft.name.split(/\s+/u).filter(Boolean).join(' ')
  if (name === '' || [...name].length > NAME_MAX) {
    return { ok: false, error: `Le nom du clan tient en 1 à ${NAME_MAX} caractères.` }
  }
  const trimmed = draft.tag.trim()
  const bracketed = trimmed.startsWith('[') && trimmed.endsWith(']')
  const tag = (bracketed ? trimmed.slice(1, -1) : trimmed).trim()
  if (tag === '') return { ok: true, value: { name, tag: null } }
  const { length } = [...tag]
  if (length < TAG_MIN || length > TAG_MAX || !/^[\p{L}\p{N}]+$/u.test(tag)) {
    return {
      ok: false,
      error: `Le tag tient en ${TAG_MIN} à ${TAG_MAX} lettres ou chiffres, sans espace (ex. KRA).`,
    }
  }
  return { ok: true, value: { name, tag } }
}

const parisDay = (at: number): string =>
  new Intl.DateTimeFormat('en-CA', { timeZone: 'Europe/Paris' }).format(new Date(at))

/** Date, heure et précision d'un affrontement → corps de la requête (l'heure du jour même est vérifiée par le bot). */
export const checkClash = (
  draft: { date: string; time: string; note: string },
  now: number,
): Checked<{ date: string | null; time: string | null; note: string | null }> => {
  const date = draft.date.trim() || null
  const time = draft.time.trim() || null
  const note = draft.note.trim() || null
  if (date !== null && date > parisDay(now)) {
    return { ok: false, error: 'Un affrontement se note une fois passé : la date est dans le futur.' }
  }
  if (note !== null && [...note].length > CLASH_NOTE_MAX) {
    return { ok: false, error: `La précision tient en ${CLASH_NOTE_MAX} caractères.` }
  }
  return { ok: true, value: { date, time, note } }
}

/** Clans d'un statut (`tous` : tous) dont le nom ou le tag correspond à la recherche. */
export const filterClans = (
  clans: readonly ClanSummaryView[],
  status: ClanStatus | 'tous',
  query: string,
): ClanSummaryView[] =>
  clans.filter((clan) => (status === 'tous' || clan.status === status) && matchesQuery(query, clan.name, clan.tag))

const count = (value: number, word: string) => `${value} ${word}${value > 1 ? 's' : ''}`

/** « 2 victoires · 1 défaite · 0 nul » (comme le bot). */
export const tallyLabel = (tally: ClanTally): string =>
  tally.victories + tally.defeats + tally.draws === 0
    ? 'Aucun affrontement connu'
    : [count(tally.victories, 'victoire'), count(tally.defeats, 'défaite'), count(tally.draws, 'nul')].join(' · ')
