import { useQuery } from '@tanstack/react-query'

import { annoncesQuery } from '@/api/queries-annonces'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { AnnoncesView } from '@/pages/annonces/AnnoncesView'

export const AnnoncesPage = () => {
  const { guild } = useGuild()
  const allowed = hasPerm(guild, 'annonces.voir')
  const query = useQuery({ ...annoncesQuery(guild.id), enabled: allowed })
  if (!allowed) return <Forbidden>Les annonces sont réservées aux membres du clan.</Forbidden>
  return (
    <>
      <PageHeader
        title="Annonces"
        description={`${guild.name} · patch notes Steam du jeu, résumés et annonces du staff`}
      />
      {query.isPending ? (
        <PageSkeleton stats={0} rows={3} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <AnnoncesView guildId={guild.id} board={query.data} />
      )}
    </>
  )
}
