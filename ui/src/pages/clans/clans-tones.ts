// Teintes des badges des clans adverses : statut diplomatique, issue d'un affrontement.

import type { ClanOutcome, ClanStatus } from '@/api/types'
import type { BadgeVariant } from '@/atoms/Badge'

export const STATUS_TONES: Record<ClanStatus, BadgeVariant> = {
  allie: 'success',
  treve: 'user',
  neutre: 'neutral',
  hostile: 'danger',
}

export const OUTCOME_TONES: Record<ClanOutcome, BadgeVariant> = {
  victoire: 'success',
  defaite: 'danger',
  nul: 'neutral',
}
