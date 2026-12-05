import { useQuery } from '@tanstack/react-query'

import { matesQuery } from '@/api/queries-mates'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { MatesView } from '@/pages/mates/MatesView'
import { NewSearchDialog } from '@/pages/mates/NewSearchDialog'

export const MatesPage = () => {
  const { guild } = useGuild()
  const allowed = hasPerm(guild, 'mates.chercher')
  const query = useQuery({ ...matesQuery(guild.id), enabled: allowed })
  if (!allowed) return <Forbidden>La recherche de mates est réservée aux membres du clan.</Forbidden>
  return (
    <>
      <PageHeader
        title="Recherche de mates"
        description={`${guild.name} · trouver avec qui jouer, groupes en cours et joueurs seuls en jeu`}
        actions={guild.inGroup && query.data ? <NewSearchDialog guildId={guild.id} board={query.data} /> : undefined}
      />
      {query.isPending ? (
        <PageSkeleton stats={0} rows={3} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <MatesView
          guildId={guild.id}
          board={query.data}
          canAct={guild.inGroup}
          sheets={hasPerm(guild, 'membre.fiche') ? guild.id : undefined}
        />
      )}
    </>
  )
}
