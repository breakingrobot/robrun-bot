// Teintes des badges de l'alerte raid : issue d'une alerte close.

import type { RaidOutcome } from '@/api/types'
import type { BadgeVariant } from '@/atoms/Badge'

export const OUTCOME_TONES: Record<RaidOutcome, BadgeVariant> = {
  repousse: 'success',
  raidee: 'danger',
  fausse_alerte: 'neutral',
}
