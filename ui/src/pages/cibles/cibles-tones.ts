// Teintes des badges des cibles de raid : statut.

import type { CibleStatus } from '@/api/types'
import type { BadgeVariant } from '@/atoms/Badge'

export const STATUS_TONES: Record<CibleStatus, BadgeVariant> = {
  reperee: 'brand',
  planifiee: 'warning',
  raidee: 'danger',
  vide: 'neutral',
}
