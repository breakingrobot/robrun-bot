import { createFileRoute } from '@tanstack/react-router'

import { BonsPlansPage } from '@/pages/bonsplans/BonsPlansPage'

export const Route = createFileRoute('/serveurs/$guildId/bons-plans')({ component: BonsPlansPage })
