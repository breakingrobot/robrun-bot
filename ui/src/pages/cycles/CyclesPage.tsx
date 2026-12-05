import { useQuery } from '@tanstack/react-query'
import { getRouteApi } from '@tanstack/react-router'

import { cyclesQuery } from '@/api/queries-clan'
import { hasPerm, seesClan } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { CyclesView } from '@/pages/cycles/CyclesView'
import { OpenCycleDialog } from '@/pages/cycles/OpenCycleDialog'

const route = getRouteApi('/serveurs/$guildId/cycles/')

export const CyclesPage = () => {
  const { guild } = useGuild()
  const search = route.useSearch()
  const query = useQuery({ ...cyclesQuery(guild.id, search.page ?? 1), enabled: seesClan(guild) })
  if (!seesClan(guild)) return <Forbidden>Les cycles sont réservés aux membres du clan.</Forbidden>
  return (
    <>
      <PageHeader
        title="Cycles"
        description={`${guild.name} · serveur du clan, wipe, objectifs et prochain serveur`}
        actions={hasPerm(guild, 'cycle.gerer') ? <OpenCycleDialog guildId={guild.id} /> : undefined}
      />
      {query.isPending ? (
        <PageSkeleton stats={2} rows={6} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <CyclesView data={query.data} fetchedAt={query.dataUpdatedAt} />
      )}
    </>
  )
}
