import { getRouteApi } from '@tanstack/react-router'

import { GuerreScreen } from '@/pages/guerre/GuerreScreen'

const route = getRouteApi('/serveurs/$guildId/guerre')

/** Route de l'écran de guerre : l'op suivie vient de l'adresse (`?op=`). */
export const GuerrePage = () => {
  const search = route.useSearch()
  const navigate = route.useNavigate()
  return <GuerreScreen wanted={search.op} onPick={(op) => void navigate({ search: { op }, replace: true })} />
}
