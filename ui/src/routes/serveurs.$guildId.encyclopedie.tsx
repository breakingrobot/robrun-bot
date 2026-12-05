import { createFileRoute } from '@tanstack/react-router'

import { EncyclopediePage } from '@/pages/encyclopedie/EncyclopediePage'

export const Route = createFileRoute('/serveurs/$guildId/encyclopedie')({ component: EncyclopediePage })
