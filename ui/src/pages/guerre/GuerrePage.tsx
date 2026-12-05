import { useQuery } from '@tanstack/react-query'
import { getRouteApi } from '@tanstack/react-router'
import { useEffect } from 'react'

import { homeQuery } from '@/api/queries-clan'
import { opsQuery } from '@/api/queries-ops'
import { raidQuery } from '@/api/queries-raid'
import { useNow } from '@/hooks/use-now'
import { hasPerm, seesClan } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Forbidden } from '@/molecules/Forbidden'
import { PageSkeleton } from '@/molecules/PageSkeleton'
import { QueryError } from '@/molecules/QueryError'
import { GuerreView } from '@/pages/guerre/GuerreView'
import { WarToolbar } from '@/pages/guerre/WarToolbar'

const route = getRouteApi('/serveurs/$guildId/guerre')

/**
 * La page couvre tout l'écran : la page dessous ne défile pas tant qu'elle est ouverte. Sur grand écran, l'écran
 * de guerre lui-même ne défile pas ; sur téléphone, il défile en hauteur.
 */
const useLockedScroll = () => {
  useEffect(() => {
    const root = document.documentElement
    const before = root.style.overflow
    root.style.overflow = 'hidden'
    return () => {
      root.style.overflow = before
    }
  }, [])
}

/**
 * Écran de guerre, pour un second moniteur : couvre l'espace du serveur (dont le flux en direct reste ouvert)
 * et assemble les ops (`op.repondre`), les alertes raid (`raid.alerter`) et qui est en jeu (`steam.voir`).
 */
export const GuerrePage = () => {
  const { guild } = useGuild()
  const search = route.useSearch()
  const navigate = route.useNavigate()
  const allowed = hasPerm(guild, 'op.repondre')
  const seesRaid = allowed && hasPerm(guild, 'raid.alerter')
  const seesGame = allowed && hasPerm(guild, 'steam.voir') && seesClan(guild)
  const ops = useQuery({ ...opsQuery(guild.id), enabled: allowed })
  const raid = useQuery({ ...raidQuery(guild.id), enabled: seesRaid })
  const home = useQuery({ ...homeQuery(guild.id), enabled: seesGame })
  // Compte à rebours à la seconde, sans recharger les données.
  const now = useNow(1000)
  useLockedScroll()
  if (!allowed) return <Forbidden>L’écran de guerre suit les ops : il est réservé aux membres du clan.</Forbidden>
  return (
    <div
      id="ecran-guerre"
      className="fixed inset-0 z-50 flex flex-col gap-3 overflow-y-auto bg-canvas p-4 lg:overflow-hidden lg:p-6"
    >
      <WarToolbar guildId={guild.id} guildName={guild.name} />
      <div className="lg:min-h-0 lg:flex-1">
        {ops.isPending ? (
          <PageSkeleton stats={0} rows={3} />
        ) : ops.isError ? (
          <QueryError error={ops.error} retry={() => void ops.refetch()} />
        ) : (
          <GuerreView
            board={ops.data}
            raid={seesRaid && raid.data ? raid.data.open : null}
            home={seesGame && home.data ? home.data : null}
            now={now}
            wanted={search.op}
            onPick={(op) => void navigate({ search: { op }, replace: true })}
          />
        )}
      </div>
    </div>
  )
}
