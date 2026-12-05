import { createFileRoute } from '@tanstack/react-router'

import { RaidPage } from '@/pages/raid/RaidPage'

export const Route = createFileRoute('/serveurs/$guildId/raid')({ component: RaidPage })
