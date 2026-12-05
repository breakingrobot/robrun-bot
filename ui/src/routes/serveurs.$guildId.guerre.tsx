import { createFileRoute } from '@tanstack/react-router'

import { compact, searchString } from '@/lib/search'
import type { GuerreSearch } from '@/pages/guerre/guerre-search'
import { GuerrePage } from '@/pages/guerre/GuerrePage'

export const Route = createFileRoute('/serveurs/$guildId/guerre')({
  validateSearch: (search: Record<string, unknown>): GuerreSearch => compact({ op: searchString(search['op']) }),
  component: GuerrePage,
})
