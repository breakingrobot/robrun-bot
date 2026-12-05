import { createFileRoute } from '@tanstack/react-router'

import { CycleDetailPage } from '@/pages/cycles/CycleDetailPage'

export const Route = createFileRoute('/serveurs/$guildId/cycles/$cycleId')({ component: CycleDetailPage })
