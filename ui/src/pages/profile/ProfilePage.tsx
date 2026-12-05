import { useQuery } from '@tanstack/react-query'
import { getRouteApi } from '@tanstack/react-router'

import { memberSheetQuery } from '@/api/queries-clan'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { ProfileView } from '@/pages/profile/ProfileView'

const route = getRouteApi('/serveurs/$guildId/membres/$userId')

export const ProfilePage = () => {
  const { guild, userId: me } = useGuild()
  const { userId } = route.useParams()
  const allowed = userId === me || hasPerm(guild, 'membre.fiche')
  const query = useQuery({ ...memberSheetQuery(guild.id, userId), enabled: allowed })
  if (!allowed) return <Forbidden>La fiche des autres membres est réservée aux Lieutenants et au-dessus.</Forbidden>
  if (query.isPending) return <PageSkeleton stats={3} rows={4} />
  if (query.isError) return <QueryError error={query.error} retry={() => void query.refetch()} />
  return <ProfileView sheet={query.data} />
}
