import { createFileRoute } from '@tanstack/react-router'

import { compact, searchString } from '@/lib/search'
import type { SanctionsSearch } from '@/pages/sanctions/sanctions-search'
import { SanctionsPage } from '@/pages/sanctions/SanctionsPage'

export const Route = createFileRoute('/serveurs/$guildId/sanctions')({
  validateSearch: (search: Record<string, unknown>): SanctionsSearch =>
    compact({ membre: searchString(search['membre']) }),
  component: SanctionsPage,
})
