import { createFileRoute } from '@tanstack/react-router'

import { ProfilePage } from '@/pages/profile/ProfilePage'

export const Route = createFileRoute('/serveurs/$guildId/membres/$userId')({ component: ProfilePage })
