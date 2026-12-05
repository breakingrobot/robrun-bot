import { useQuery } from '@tanstack/react-query'

import { ciblesExportHref, ciblesQuery } from '@/api/queries-cibles'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { CsvButton } from '@/molecules/CsvButton'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { CiblesView } from '@/pages/cibles/CiblesView'

export const CiblesPage = () => {
  const { guild } = useGuild()
  const allowed = hasPerm(guild, 'cible.voir')
  const query = useQuery({ ...ciblesQuery(guild.id), enabled: allowed })
  if (!allowed) return <Forbidden>Les cibles de raid sont réservées aux membres du clan.</Forbidden>
  return (
    <>
      <PageHeader
        title="Cibles de raid"
        description={`${guild.name} · bases repérées, intérêt du clan, ops de raid`}
        actions={query.data?.canManage ? <CsvButton href={ciblesExportHref(guild.id)} /> : undefined}
      />
      {query.isPending ? (
        <PageSkeleton stats={0} rows={3} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <CiblesView guildId={guild.id} board={query.data} canAct={guild.inGroup} />
      )}
    </>
  )
}
