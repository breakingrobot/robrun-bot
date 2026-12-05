import { useQuery } from '@tanstack/react-query'
import { getRouteApi, useNavigate } from '@tanstack/react-router'

import { statsQuery } from '@/api/queries-stats'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/atoms/Select'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { compact } from '@/lib/search'
import { periodOptions } from '@/lib/stats'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { StatsView } from '@/pages/classements/StatsView'

const route = getRouteApi('/serveurs/$guildId/classements')

export const ClassementsPage = () => {
  const { guild, userId } = useGuild()
  const search = route.useSearch()
  const navigate = useNavigate({ from: '/serveurs/$guildId/classements' })
  const allowed = hasPerm(guild, 'stats.voir')
  const query = useQuery({ ...statsQuery(guild.id, search.cycle), enabled: allowed })
  if (!allowed) return <Forbidden>Les classements sont réservés aux membres du clan.</Forbidden>
  const { data } = query
  const period = data ? (data.cycleId ?? 'tout') : undefined
  return (
    <>
      <PageHeader
        title="Classements"
        description={`${guild.name} · temps de jeu, assiduité, défenses et distinctions`}
        actions={
          data && period ? (
            <Select
              value={period}
              onValueChange={(value) => void navigate({ search: (current) => compact({ ...current, cycle: value }) })}
            >
              <SelectTrigger aria-label="Période" className="w-64 max-w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {periodOptions(data.cycles).map((option) => (
                  <SelectItem key={option.value} value={option.value}>
                    {option.label}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          ) : undefined
        }
      />
      {query.isPending ? (
        <PageSkeleton stats={4} rows={6} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <StatsView
          guildId={guild.id}
          data={query.data}
          userId={userId}
          sheets={hasPerm(guild, 'membre.fiche') ? guild.id : undefined}
        />
      )}
    </>
  )
}
