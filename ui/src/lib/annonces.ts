// Annonces Steam : libellés des états, contrôle du résumé d'un Lead avant envoi (mêmes règles que le bot).

import type { AnnonceStatus } from '@/api/types'

/** Longueur maximale du résumé, en caractères (comme `chars().count()` côté bot). */
export const SUMMARY_MAX = 1000

export const STATUS_LABELS: Record<AnnonceStatus, string> = {
  publiee: 'Publiée sur Discord',
  a_publier: 'En attente de publication',
  /** Antérieure au réglage du salon, ou refusée par Discord pendant plus de 7 jours. */
  historique: 'Non publiée',
}

/** Caractères au sens du bot : points de code, pas unités UTF-16. */
export const charCount = (text: string): number => [...text].length

export type SummaryCheck = { ok: true; value: string } | { ok: false; error: string }

/** Résumé saisi : espaces de bord retirés ; vide = retrait du résumé. */
export const checkSummary = (raw: string): SummaryCheck => {
  const value = raw.trim()
  if (charCount(value) > SUMMARY_MAX) {
    return { ok: false, error: `Le résumé tient en ${SUMMARY_MAX} caractères au plus.` }
  }
  return { ok: true, value }
}

/** Effet de l'enregistrement : rien à changer, écrire, ou retirer le résumé. */
export const summaryAction = (current: string | null, draft: string): 'none' | 'write' | 'remove' => {
  const next = draft.trim()
  if (next === (current ?? '')) return 'none'
  return next === '' ? 'remove' : 'write'
}
