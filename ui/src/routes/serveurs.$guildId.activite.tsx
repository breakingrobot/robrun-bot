import { createFileRoute } from '@tanstack/react-router'

import { compact } from '@/lib/search'
import type { ActiviteSearch } from '@/pages/activite/activite-search'
import { PERIODS } from '@/pages/activite/activite-search'
import { ActivitePage } from '@/pages/activite/ActivitePage'

export const Route = createFileRoute('/serveurs/$guildId/activite')({
  validateSearch: (search: Record<string, unknown>): ActiviteSearch =>
    compact({ jours: PERIODS.find((period) => String(period) === String(search['jours'])) }),
  component: ActivitePage,
})
