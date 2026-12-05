import { createFileRoute } from '@tanstack/react-router'

import { OpsPage } from '@/pages/ops/OpsPage'

export const Route = createFileRoute('/serveurs/$guildId/ops')({ component: OpsPage })
