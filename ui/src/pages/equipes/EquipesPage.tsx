import { useQuery } from '@tanstack/react-query'
import { getRouteApi, useNavigate } from '@tanstack/react-router'

import { cyclesQuery } from '@/api/queries-clan'
import { ToggleGroup, ToggleGroupItem } from '@/atoms/ToggleGroup'
import { cycleTitle } from '@/lib/clan'
import { seesClan } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { EmptyState } from '@/molecules/EmptyState'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { BoardPanel } from '@/pages/equipes/BoardPanel'

const route = getRouteApi('/serveurs/$guildId/equipes')

export const EquipesPage = () => {
  const { guild } = useGuild()
  const search = route.useSearch()
  const navigate = useNavigate({ from: '/serveurs/$guildId/equipes' })
  const cycles = useQuery({ ...cyclesQuery(guild.id, 1), enabled: seesClan(guild) })
  if (!seesClan(guild)) return <Forbidden>Les équipes sont réservées aux membres du clan.</Forbidden>
  if (cycles.isPending) return <PageSkeleton stats={0} rows={6} />
  if (cycles.isError) return <QueryError error={cycles.error} retry={() => void cycles.refetch()} />
  const { active } = cycles.data
  const current = active.find((cycle) => cycle.id === search.cycle) ?? active[0]
  return (
    <>
      <PageHeader title="Équipes" description={current ? `${guild.name} · ${cycleTitle(current)}` : guild.name}>
        {active.length > 1 && current && (
          <ToggleGroup
            type="single"
            value={current.id}
            aria-label="Cycle"
            className="mt-3"
            onValueChange={(value) => {
              if (value) void navigate({ search: { cycle: value }, replace: true })
            }}
          >
            {active.map((cycle) => (
              <ToggleGroupItem key={cycle.id} value={cycle.id}>
                {cycleTitle(cycle)}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        )}
      </PageHeader>
      {current ? (
        <BoardPanel cycleId={current.id} otherCycles={active.filter((cycle) => cycle.id !== current.id)} />
      ) : (
        <EmptyState title="Aucun cycle en cours">
          Les équipes se forment pour un cycle : un Lead déclare d’abord le serveur du clan sur la page Cycles.
        </EmptyState>
      )}
    </>
  )
}
