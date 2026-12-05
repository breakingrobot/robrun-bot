import { createFileRoute } from '@tanstack/react-router'

import { STEAM_OUTCOME_KEYS } from '@/lib/clan'
import type { SteamOutcome } from '@/lib/clan'
import { compact, searchOneOf } from '@/lib/search'
import { LivePage } from '@/pages/live/LivePage'

export const Route = createFileRoute('/serveurs/$guildId/')({
  validateSearch: (search: Record<string, unknown>): { steam?: SteamOutcome } =>
    compact({ steam: searchOneOf(search['steam'], STEAM_OUTCOME_KEYS) }),
  component: LivePage,
})
