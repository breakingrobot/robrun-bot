import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { CalendarArrowDown, MonitorPlay } from 'lucide-react'

import { opsCalendarHref, opsQuery } from '@/api/queries-ops'
import { Button } from '@/atoms/Button'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { CreateOpDialog } from '@/pages/ops/CreateOpDialog'
import { OpsView } from '@/pages/ops/OpsView'

export const OpsPage = () => {
  const { guild } = useGuild()
  const allowed = hasPerm(guild, 'op.repondre')
  const query = useQuery({ ...opsQuery(guild.id), enabled: allowed })
  if (!allowed) return <Forbidden>Les ops sont réservées aux membres du clan.</Forbidden>
  return (
    <>
      <PageHeader
        title="Ops"
        description={`${guild.name} · conflits, raids et défenses du clan, réponses et absences`}
        actions={
          <>
            <Button asChild size="sm" variant="outline">
              <a href={opsCalendarHref(guild.id)} download="ops.ics">
                <CalendarArrowDown aria-hidden /> Agenda (.ics)
              </a>
            </Button>
            <Button asChild size="sm" variant="outline">
              <Link to="/serveurs/$guildId/guerre" params={{ guildId: guild.id }}>
                <MonitorPlay aria-hidden /> Écran de guerre
              </Link>
            </Button>
            {query.data?.canCreate && <CreateOpDialog guildId={guild.id} board={query.data} />}
          </>
        }
      />
      {query.isPending ? (
        <PageSkeleton stats={0} rows={4} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <OpsView
          guildId={guild.id}
          board={query.data}
          canAnswer={guild.inGroup}
          sheets={hasPerm(guild, 'membre.fiche') ? guild.id : undefined}
        />
      )}
    </>
  )
}
