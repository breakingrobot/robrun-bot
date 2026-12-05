// Sanctions : libellés, décompte d'un membre (même texte que le bot), message privé de l'avertissement,
// contrôle du motif avant envoi (mêmes bornes que le bot).

import type { SanctionKind, SanctionMemberView, SanctionView } from '@/api/types'

export const REASON_MAX = 1000
export const LIFT_REASON_MAX = 500

export const KIND_LABELS: Record<SanctionKind, string> = {
  avertissement: 'Avertissement',
  note: 'Note',
}

const s = (count: number) => (count > 1 ? 's' : '')

/** « 2 avertissements actifs · 1 note · 1 levée ». */
export const tallyText = ({
  activeWarnings,
  notes,
  lifted,
}: Pick<SanctionMemberView, 'activeWarnings' | 'notes' | 'lifted'>) => {
  const parts: string[] = []
  if (activeWarnings > 0) parts.push(`${activeWarnings} avertissement${s(activeWarnings)} actif${s(activeWarnings)}`)
  if (notes > 0) parts.push(`${notes} note${s(notes)}`)
  if (lifted > 0) parts.push(`${lifted} levée${s(lifted)}`)
  return parts.length === 0 ? 'Aucune sanction' : parts.join(' · ')
}

/** Ce que le membre sait de son avertissement ; `null` pour une note (jamais montrée). */
export const deliveryText = ({ kind, notified }: Pick<SanctionView, 'kind' | 'notified'>): string | null => {
  if (kind === 'note') return null
  if (notified === true) return 'Prévenu en message privé'
  if (notified === false) return 'Message privé refusé par Discord : prévenez le membre autrement'
  return 'Pas prévenu'
}

/** Erreur à montrer, ou `null` si le motif convient. */
export const checkReason = (text: string, max: number): string | null => {
  const trimmed = text.trim()
  if (trimmed.length === 0) return 'Indiquez le motif.'
  if ([...trimmed].length > max) return `${max} caractères au plus.`
  return null
}
