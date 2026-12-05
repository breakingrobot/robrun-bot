import { createFileRoute } from '@tanstack/react-router'

import { PublicPagePage } from '@/pages/page-publique/PublicPagePage'

export const Route = createFileRoute('/clan/$guildId')({ component: PublicPagePage })
