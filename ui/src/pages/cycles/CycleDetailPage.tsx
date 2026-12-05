import { useQuery } from '@tanstack/react-query'
import { getRouteApi, Link } from '@tanstack/react-router'
import { Swords } from 'lucide-react'

import { cycleQuery } from '@/api/queries-clan'
import { Button } from '@/atoms/Button'
import { cycleTitle } from '@/lib/clan'
import { formatDate } from '@/lib/format'
import { seesClan } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { CycleDetailView } from '@/pages/cycles/CycleDetailView'

const route = getRouteApi('/serveurs/$guildId/cycles/$cycleId')

export const CycleDetailPage = () => {
  const { guild } = useGuild()
  const { cycleId } = route.useParams()
  const query = useQuery({ ...cycleQuery(guild.id, cycleId), enabled: seesClan(guild) })
  if (!seesClan(guild)) return <Forbidden>Les cycles sont réservés aux membres du clan.</Forbidden>
  if (query.isPending) return <PageSkeleton stats={3} rows={6} />
  if (query.isError) return <QueryError error={query.error} retry={() => void query.refetch()} />
  const { cycle } = query.data
  return (
    <>
      <PageHeader
        title={cycleTitle(cycle)}
        description={`Du ${formatDate(cycle.openedAt)} au ${formatDate(cycle.wipeAt)}${cycle.closedAt ? ' · clos' : ''}`}
        actions={
          cycle.closedAt === null ? (
            <Button asChild size="sm" variant="outline">
              <Link to="/serveurs/$guildId/equipes" params={{ guildId: guild.id }} search={{ cycle: cycle.id }}>
                <Swords aria-hidden /> Équipes du cycle
              </Link>
            </Button>
          ) : undefined
        }
      />
      <CycleDetailView detail={query.data} fetchedAt={query.dataUpdatedAt} />
    </>
  )
}
