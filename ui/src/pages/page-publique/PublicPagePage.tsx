// Page publique d'un clan (`/clan/:guildId`), sans connexion. Désactivée : « page introuvable ».

import { useQuery } from '@tanstack/react-query'
import { getRouteApi } from '@tanstack/react-router'

import { ApiRequestError } from '@/api/client'
import { publicPageQuery } from '@/api/queries-page-publique'
import { NotFoundState } from '@/molecules/NotFoundState'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { PublicClanCard } from '@/pages/page-publique/PublicClanCard'
import { PageContainer } from '@/templates/PageContainer'

const route = getRouteApi('/clan/$guildId')

export const PublicPagePage = () => {
  const { guildId } = route.useParams()
  const query = useQuery(publicPageQuery(guildId))
  return (
    <PageContainer>
      <div className="mx-auto max-w-2xl">
        {query.isPending ? (
          <PageSkeleton stats={0} rows={2} />
        ) : query.isError ? (
          query.error instanceof ApiRequestError && query.error.status === 404 ? (
            <NotFoundState>Ce clan n’a pas de page publique, ou elle n’est pas publiée.</NotFoundState>
          ) : (
            <QueryError error={query.error} retry={() => void query.refetch()} />
          )
        ) : (
          <PublicClanCard page={query.data} />
        )}
      </div>
    </PageContainer>
  )
}
