import { createFileRoute } from '@tanstack/react-router'

import { NotificationsPage } from '@/pages/notifications/NotificationsPage'

export const Route = createFileRoute('/serveurs/$guildId/notifications')({ component: NotificationsPage })
