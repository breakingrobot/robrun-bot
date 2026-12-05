import { useQuery } from '@tanstack/react-query'

import { raidQuery } from '@/api/queries-raid'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { DefenseToggle } from '@/pages/raid/DefenseToggle'
import { RaidView } from '@/pages/raid/RaidView'

export const RaidPage = () => {
  const { guild } = useGuild()
  const allowed = hasPerm(guild, 'raid.alerter')
  const query = useQuery({ ...raidQuery(guild.id), enabled: allowed })
  if (!allowed) return <Forbidden>L’alerte raid est réservée aux membres du clan.</Forbidden>
  const defense = query.data?.defense
  return (
    <>
      <PageHeader
        title="Alerte raid"
        description={`${guild.name} · bases des équipes, alertes en cours et défenseurs`}
        actions={
          guild.inGroup && defense !== undefined && defense !== null ? (
            <DefenseToggle guildId={guild.id} active={defense} />
          ) : undefined
        }
      />
      {query.isPending ? (
        <PageSkeleton stats={0} rows={3} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <RaidView
          guildId={guild.id}
          board={query.data}
          canAct={guild.inGroup}
          sheets={hasPerm(guild, 'membre.fiche') ? guild.id : undefined}
        />
      )}
    </>
  )
}
