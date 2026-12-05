import { useQuery } from '@tanstack/react-query'

import { clansQuery } from '@/api/queries-clans'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { ClanDialog } from '@/pages/clans/ClanDialog'
import { ClansView } from '@/pages/clans/ClansView'

export const ClansPage = () => {
  const { guild } = useGuild()
  const allowed = hasPerm(guild, 'clan.voir')
  const query = useQuery({ ...clansQuery(guild.id), enabled: allowed })
  if (!allowed) return <Forbidden>Les clans adverses sont réservés aux membres du clan.</Forbidden>
  return (
    <>
      <PageHeader
        title="Clans"
        description={`${guild.name} · alliés, trêves, neutres et hostiles`}
        actions={
          guild.inGroup && query.data?.canManage ? (
            <ClanDialog guildId={guild.id} canSetStatus={query.data.canSetStatus} />
          ) : undefined
        }
      />
      {query.isPending ? (
        <PageSkeleton stats={0} rows={3} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <ClansView guildId={guild.id} board={query.data} canAct={guild.inGroup} />
      )}
    </>
  )
}
