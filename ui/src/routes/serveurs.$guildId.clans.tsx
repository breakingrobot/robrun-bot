import { createFileRoute } from '@tanstack/react-router'

import { ClansPage } from '@/pages/clans/ClansPage'

export const Route = createFileRoute('/serveurs/$guildId/clans')({ component: ClansPage })
