import { createFileRoute } from '@tanstack/react-router'

import { INACTIVITY_CHOICES } from '@/lib/members'
import { compact, searchString } from '@/lib/search'
import type { MembersSearch } from '@/pages/members/members-search'
import { MembersPage } from '@/pages/members/MembersPage'

const days = (value: unknown) => INACTIVITY_CHOICES.find((choice) => String(choice) === String(value))

export const Route = createFileRoute('/serveurs/$guildId/membres/')({
  validateSearch: (search: Record<string, unknown>): MembersSearch =>
    compact({
      q: searchString(search['q']),
      inactifs: days(search['inactifs']),
      nonLies: String(search['nonLies']) === '1' ? (1 as const) : undefined,
    }),
  component: MembersPage,
})
