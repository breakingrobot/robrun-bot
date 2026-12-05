import { useQuery } from '@tanstack/react-query'

import { encyclopedieQuery } from '@/api/queries-encyclopedie'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { EncyclopedieView } from '@/pages/encyclopedie/EncyclopedieView'

export const EncyclopediePage = () => {
  const { guild } = useGuild()
  const allowed = hasPerm(guild, 'encyclopedie.consulter')
  const query = useQuery({ ...encyclopedieQuery(guild.id), enabled: allowed })
  if (!allowed) return <Forbidden>L’encyclopédie est réservée aux membres du clan.</Forbidden>
  return (
    <>
      <PageHeader
        title="Encyclopédie"
        description={`${guild.name} · braquages, revente, trocs de Lenny, clés, cartes et calculateurs`}
      />
      {query.isPending ? (
        <PageSkeleton stats={0} rows={4} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <EncyclopedieView guildId={guild.id} page={query.data} />
      )}
    </>
  )
}
