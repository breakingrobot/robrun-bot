import { useQuery } from '@tanstack/react-query'

import { notificationsQuery } from '@/api/queries-notifications'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageHeader } from '@/molecules/PageHeader'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { NotificationsView } from '@/pages/notifications/NotificationsView'

export const NotificationsPage = () => {
  const { guild } = useGuild()
  const allowed = hasPerm(guild, 'notifications.regler')
  const query = useQuery({ ...notificationsQuery(guild.id), enabled: allowed })
  if (!allowed) return <Forbidden>Les notifications personnelles sont réservées aux membres du clan.</Forbidden>
  return (
    <>
      <PageHeader title="Mes notifications" description={`${guild.name} · comment le bot vous prévient`} />
      {query.isPending ? (
        <PageSkeleton stats={0} rows={4} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <NotificationsView guildId={guild.id} settings={query.data} />
      )}
    </>
  )
}
