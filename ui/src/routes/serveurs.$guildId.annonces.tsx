import { createFileRoute } from '@tanstack/react-router'

import { AnnoncesPage } from '@/pages/annonces/AnnoncesPage'

export const Route = createFileRoute('/serveurs/$guildId/annonces')({ component: AnnoncesPage })
