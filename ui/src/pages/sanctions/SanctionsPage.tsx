import { useQuery } from '@tanstack/react-query'
import { getRouteApi } from '@tanstack/react-router'

import { sanctionsQuery } from '@/api/queries-sanctions'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { NewSanctionDialog } from '@/pages/sanctions/NewSanctionDialog'
import { SanctionsView } from '@/pages/sanctions/SanctionsView'

const route = getRouteApi('/serveurs/$guildId/sanctions')

export const SanctionsPage = () => {
  const { guild } = useGuild()
  const { membre } = route.useSearch()
  // Le rôle Modo compte : l'API range `sanction.voir` dans les droits de la personne.
  const allowed = hasPerm(guild, 'sanction.voir')
  const query = useQuery({ ...sanctionsQuery(guild.id, membre), enabled: allowed })
  if (!allowed) return <Forbidden>Les sanctions sont réservées au staff et au rôle Modo.</Forbidden>
  const board = query.data
  const initial = membre ? board?.candidates.find((candidate) => candidate.id === membre) : undefined
  return (
    <>
      <PageHeader
        title="Sanctions"
        description={`${guild.name} · avertissements, notes et levées`}
        actions={
          board?.canManage ? (
            <NewSanctionDialog key={membre ?? ''} guildId={guild.id} candidates={board.candidates} initial={initial} />
          ) : undefined
        }
      />
      {query.isPending ? (
        <PageSkeleton stats={0} rows={4} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <SanctionsView
          guildId={guild.id}
          board={query.data}
          membre={membre}
          sheets={hasPerm(guild, 'membre.fiche') ? guild.id : undefined}
        />
      )}
    </>
  )
}
