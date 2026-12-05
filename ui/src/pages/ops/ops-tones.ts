// Teintes des badges des ops : réponses et résultats.

import type { OpOutcome, OpStatus } from '@/api/types'
import type { BadgeVariant } from '@/atoms/Badge'

export const STATUS_TONES: Record<OpStatus, BadgeVariant> = { present: 'success', retard: 'warning', absent: 'danger' }

export const OUTCOME_TONES: Record<OpOutcome, BadgeVariant> = {
  reussie: 'success',
  echouee: 'danger',
  annulee: 'neutral',
}
