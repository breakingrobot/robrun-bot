import { createFileRoute } from '@tanstack/react-router'

import { InfoPanelsPage } from '@/pages/infos/InfoPanelsPage'

export const Route = createFileRoute('/serveurs/$guildId/infos')({ component: InfoPanelsPage })
