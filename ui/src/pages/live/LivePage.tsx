import { useQuery } from '@tanstack/react-query'
import { getRouteApi, useNavigate } from '@tanstack/react-router'
import { useEffect } from 'react'
import { toast } from 'sonner'

import { homeQuery } from '@/api/queries-clan'
import { STEAM_OUTCOMES } from '@/lib/clan'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { LiveView } from '@/pages/live/LiveView'

const route = getRouteApi('/serveurs/$guildId/')

export const LivePage = () => {
  const { guild } = useGuild()
  const { steam } = route.useSearch()
  const navigate = useNavigate({ from: '/serveurs/$guildId/' })
  // Retour de la connexion Steam : issue en toast, puis adresse nettoyée.
  useEffect(() => {
    if (!steam) return
    const outcome = STEAM_OUTCOMES[steam]
    if (outcome.ok) toast.success(outcome.message)
    else toast.error(outcome.message)
    void navigate({ search: {}, replace: true })
  }, [steam, navigate])
  const query = useQuery({ ...homeQuery(guild.id), enabled: hasPerm(guild, 'steam.voir') })
  if (!hasPerm(guild, 'steam.voir')) {
    return <Forbidden>Voir qui est en jeu est réservé aux membres du clan.</Forbidden>
  }
  return (
    <>
      <PageHeader title="En direct" description={`${guild.name} · qui est en jeu, cycles en cours, trios`} />
      {query.isPending ? (
        <PageSkeleton stats={2} rows={5} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <LiveView home={query.data} fetchedAt={query.dataUpdatedAt} />
      )}
    </>
  )
}
