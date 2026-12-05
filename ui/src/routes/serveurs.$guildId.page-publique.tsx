import { createFileRoute } from '@tanstack/react-router'

import { PublicPageEditorPage } from '@/pages/page-publique/PublicPageEditorPage'

export const Route = createFileRoute('/serveurs/$guildId/page-publique')({ component: PublicPageEditorPage })
