import { createFileRoute } from '@tanstack/react-router'

import { MinuteursPage } from '@/pages/minuteurs/MinuteursPage'

export const Route = createFileRoute('/serveurs/$guildId/minuteurs')({ component: MinuteursPage })
