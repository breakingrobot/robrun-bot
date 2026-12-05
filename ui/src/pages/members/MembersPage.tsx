import { useQuery } from '@tanstack/react-query'

import { membersQuery } from '@/api/queries-clan'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { QueryError } from '@/molecules/QueryError'
import { TableSkeleton } from '@/molecules/TableSkeleton'
import { MembersView } from '@/pages/members/MembersView'

export const MembersPage = () => {
  const { guild } = useGuild()
  const query = useQuery({ ...membersQuery(guild.id), enabled: hasPerm(guild, 'steam.voir') })
  if (!hasPerm(guild, 'steam.voir')) return <Forbidden>La liste des membres est réservée au clan.</Forbidden>
  return (
    <>
      <PageHeader title="Membres" description={`${guild.name} · comptes Steam, état et temps de jeu`} />
      {query.isPending ? (
        <TableSkeleton rows={8} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <MembersView data={query.data} />
      )}
    </>
  )
}
