import { createFileRoute } from '@tanstack/react-router'

import { STATUS_ORDER } from '@/lib/cibles'
import { compact, searchOneOf, searchString } from '@/lib/search'
import { ETATS } from '@/pages/cibles/cibles-search'
import type { CiblesSearch } from '@/pages/cibles/cibles-search'
import { CiblesPage } from '@/pages/cibles/CiblesPage'

export const Route = createFileRoute('/serveurs/$guildId/cibles')({
  validateSearch: (search: Record<string, unknown>): CiblesSearch =>
    compact({
      cible: searchString(search['cible']),
      etat: searchOneOf(search['etat'], ETATS),
      statut: searchOneOf(search['statut'], STATUS_ORDER),
    }),
  component: CiblesPage,
})
