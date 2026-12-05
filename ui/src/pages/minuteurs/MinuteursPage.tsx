import { useQuery } from '@tanstack/react-query'

import { timersQuery } from '@/api/queries-minuteurs'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { MinuteursView } from '@/pages/minuteurs/MinuteursView'

export const MinuteursPage = () => {
  const { guild } = useGuild()
  const allowed = hasPerm(guild, 'minuteur.utiliser')
  const query = useQuery({ ...timersQuery(guild.id), enabled: allowed })
  if (!allowed) return <Forbidden>Les minuteurs sont réservés aux membres du clan.</Forbidden>
  return (
    <>
      <PageHeader
        title="Minuteurs"
        description={`${guild.name} · culture, labo, congélateur, cargo, coffre, blanchiment`}
      />
      {query.isPending ? (
        <PageSkeleton stats={0} rows={3} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <MinuteursView
          guildId={guild.id}
          board={query.data}
          canAct={guild.inGroup}
          sheets={hasPerm(guild, 'membre.fiche') ? guild.id : undefined}
        />
      )}
    </>
  )
}
