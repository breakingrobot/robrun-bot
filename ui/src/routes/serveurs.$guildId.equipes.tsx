import { createFileRoute } from '@tanstack/react-router'

import { compact, searchString } from '@/lib/search'
import type { EquipesSearch } from '@/pages/equipes/equipes-search'
import { EquipesPage } from '@/pages/equipes/EquipesPage'

export const Route = createFileRoute('/serveurs/$guildId/equipes')({
  validateSearch: (search: Record<string, unknown>): EquipesSearch => compact({ cycle: searchString(search['cycle']) }),
  component: EquipesPage,
})
