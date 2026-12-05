import { useQuery } from '@tanstack/react-query'

import { bonsPlansQuery } from '@/api/queries-bonsplans'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { BonsPlansView } from '@/pages/bonsplans/BonsPlansView'
import { ProposeDialog } from '@/pages/bonsplans/ProposeDialog'

export const BonsPlansPage = () => {
  const { guild } = useGuild()
  const allowed = hasPerm(guild, 'bonplan.proposer')
  const query = useQuery({ ...bonsPlansQuery(guild.id), enabled: allowed })
  if (!allowed) return <Forbidden>Les bons plans sont réservés aux membres du clan.</Forbidden>
  return (
    <>
      <PageHeader
        title="Bons plans"
        description={`${guild.name} · astuces proposées par les membres, relues par le staff`}
        actions={
          query.data?.canPropose ? <ProposeDialog guildId={guild.id} categories={query.data.categories} /> : undefined
        }
      />
      {query.isPending ? (
        <PageSkeleton stats={0} rows={3} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <BonsPlansView guildId={guild.id} board={query.data} />
      )}
    </>
  )
}
