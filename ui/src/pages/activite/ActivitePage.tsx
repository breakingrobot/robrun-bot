import { useQuery } from '@tanstack/react-query'
import { getRouteApi, useNavigate } from '@tanstack/react-router'

import { heatmapQuery } from '@/api/queries-clan'
import { ToggleGroup, ToggleGroupItem } from '@/atoms/ToggleGroup'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { PERIODS } from '@/pages/activite/activite-search'
import { ActiviteView } from '@/pages/activite/ActiviteView'

const route = getRouteApi('/serveurs/$guildId/activite')

export const ActivitePage = () => {
  const { guild } = useGuild()
  const search = route.useSearch()
  const navigate = useNavigate({ from: '/serveurs/$guildId/activite' })
  const days = search.jours ?? 28
  const query = useQuery({ ...heatmapQuery(guild.id, days), enabled: hasPerm(guild, 'steam.voir') })
  if (!hasPerm(guild, 'steam.voir')) return <Forbidden>Les heures de jeu sont réservées au clan.</Forbidden>
  return (
    <>
      <PageHeader
        title="Heures de jeu"
        description={`${guild.name} · quand le clan joue, heure de Paris`}
        actions={
          <ToggleGroup
            type="single"
            value={String(days)}
            aria-label="Période"
            onValueChange={(value) => {
              const next = PERIODS.find((period) => String(period) === value)
              if (next) void navigate({ search: next === 28 ? {} : { jours: next }, replace: true })
            }}
          >
            {PERIODS.map((period) => (
              <ToggleGroupItem key={period} value={String(period)}>
                {period} j
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        }
      />
      {query.isPending ? (
        <PageSkeleton stats={0} rows={7} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <ActiviteView heatmap={query.data} />
      )}
    </>
  )
}
