import { createFileRoute } from '@tanstack/react-router'

import { MatesPage } from '@/pages/mates/MatesPage'

export const Route = createFileRoute('/serveurs/$guildId/mates')({ component: MatesPage })
