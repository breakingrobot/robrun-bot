// Outils du clan sans React : compte à rebours du wipe, libellés, couleurs d'équipe, inactivité.

import type { CycleSummary, MemberRow, PresenceState, WipeSource } from '@/api/types'

const DAY = 86_400_000

/** Temps restant avant le wipe : « 4 j 3 h », « 5 h 07 ». `null` : wipe passé. */
export const countdown = (secondsLeft: number | null): string => {
  if (secondsLeft === null) return 'wipe passé'
  const minutes = Math.floor(secondsLeft / 60)
  if (minutes < 1) return 'moins d’une minute'
  if (minutes < 60) return `${minutes} min`
  if (minutes < 1440) return `${Math.floor(minutes / 60)} h ${String(minutes % 60).padStart(2, '0')}`
  return `${Math.floor(minutes / 1440)} j ${Math.floor((minutes % 1440) / 60)} h`
}

/** « Brume Rouge · EU-0 1810 », ou l'identifiant seul. */
export const cycleTitle = (cycle: Pick<CycleSummary, 'serverId' | 'serverName'>): string =>
  cycle.serverName ? `${cycle.serverName} · ${cycle.serverId}` : cycle.serverId

export const WIPE_SOURCES: Record<WipeSource, string> = {
  calcul: 'Calculé : ouverture + 7 jours',
  estimation: 'Estimé par ROB RUN Status',
  manuel: 'Saisi à la main',
}

/** Version courte, après l'heure du wipe. */
export const WIPE_SHORT: Record<WipeSource, string> = {
  calcul: 'calculé',
  estimation: 'estimé',
  manuel: 'saisi à la main',
}

export const PRESENCE_LABELS: Record<PresenceState, string> = {
  ingame: 'En jeu',
  other: 'Autre jeu',
  online: 'En ligne',
  offline: 'Hors ligne',
  private: 'Profil privé',
}

/** Couleur d'équipe `0xRRGGBB` → `#rrggbb`. */
export const colorHex = (color: number | null): string | null =>
  color === null ? null : `#${color.toString(16).padStart(6, '0')}`

/** `#rrggbb` (champ couleur) → entier `0xRRGGBB` ; `null` si la saisie n'est pas une couleur. */
export const colorInt = (hex: string): number | null =>
  /^#[\da-f]{6}$/iu.test(hex) ? Number.parseInt(hex.slice(1), 16) : null

/** Jours entiers depuis la dernière session de jeu ; `null` si jamais vu en jeu. */
export const inactiveSince = (row: MemberRow, now = Date.now()): number | null => {
  if (!row.lastSessionAt) return null
  return Math.floor((now - Date.parse(row.lastSessionAt)) / DAY)
}

/**
 * Inactif depuis plus de `days` jours (ou jamais vu en jeu). Pas de verdict sans compte lié et
 * visible : on ne sait rien de son temps de jeu.
 */
export const isInactive = (row: MemberRow, days: number, now = Date.now()): boolean => {
  if (row.linked !== true) return false
  if (row.presence?.state === 'ingame') return false
  const since = inactiveSince(row, now)
  return since === null || since >= days
}

const pad = (value: number) => String(value).padStart(2, '0')

/** Instant ISO → valeur d'un champ `datetime-local` (heure du navigateur). */
export const toLocalInput = (iso: string): string => {
  const date = new Date(iso)
  if (Number.isNaN(date.getTime())) return ''
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`
}

/** Valeur d'un champ `datetime-local` → instant ISO ; `null` si vide ou invalide. */
export const fromLocalInput = (value: string): string | null => {
  if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$/u.test(value)) return null
  const date = new Date(value)
  return Number.isNaN(date.getTime()) ? null : date.toISOString()
}

/** Limites du bot (src/modules) : nom d'équipe, créneau, objectif du jour, nom du serveur de jeu. */
export const LIMITS = { teamName: 32, slot: 40, goal: 100, serverName: 40 } as const

/** Issue de la connexion Steam (`/serveurs/:id?steam=…`, renvoyée par le bot). */
export const STEAM_OUTCOMES = {
  lie: { ok: true, message: 'Compte Steam lié : vous apparaissez dans « Qui est en jeu ».' },
  refuse: { ok: false, message: 'Steam n’a pas confirmé la connexion. Réessayez depuis votre fiche.' },
  pris: { ok: false, message: 'Ce compte Steam est déjà lié à un autre membre. Demandez à un Lead.' },
  'non-membre': { ok: false, message: 'Seuls les membres du clan peuvent lier un compte Steam.' },
  erreur: { ok: false, message: 'La liaison a échoué de notre côté. Réessayez dans un instant.' },
} as const

export type SteamOutcome = keyof typeof STEAM_OUTCOMES

export const STEAM_OUTCOME_KEYS: readonly SteamOutcome[] = ['lie', 'refuse', 'pris', 'non-membre', 'erreur']
