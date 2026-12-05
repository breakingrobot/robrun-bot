import { createFileRoute } from '@tanstack/react-router'

import { HealthPage } from '@/pages/health/HealthPage'

export const Route = createFileRoute('/serveurs/$guildId/sante')({
  component: HealthPage,
})
