import { createFileRoute } from '@tanstack/react-router'

import { compact, searchString } from '@/lib/search'
import type { ClassementsSearch } from '@/pages/classements/classements-search'
import { ClassementsPage } from '@/pages/classements/ClassementsPage'

export const Route = createFileRoute('/serveurs/$guildId/classements')({
  validateSearch: (search: Record<string, unknown>): ClassementsSearch =>
    compact({ cycle: searchString(search['cycle']) }),
  component: ClassementsPage,
})
