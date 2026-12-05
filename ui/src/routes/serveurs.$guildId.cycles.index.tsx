import { createFileRoute } from '@tanstack/react-router'

import { compact, searchPage } from '@/lib/search'
import type { CyclesSearch } from '@/pages/cycles/cycles-search'
import { CyclesPage } from '@/pages/cycles/CyclesPage'

export const Route = createFileRoute('/serveurs/$guildId/cycles/')({
  validateSearch: (search: Record<string, unknown>): CyclesSearch => compact({ page: searchPage(search['page']) }),
  component: CyclesPage,
})
