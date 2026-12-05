import { Gamepad2 } from 'lucide-react'

import type { Home } from '@/api/types'
import { plural } from '@/lib/format'
import { useGuild } from '@/lib/guild-context'
import { EmptyState } from '@/molecules/EmptyState'
import { Section } from '@/molecules/Section'
import { CycleCard } from '@/organisms/CycleCard'
import { PlayersInGame } from '@/pages/live/PlayersInGame'
import { TeamsInGame } from '@/pages/live/TeamsInGame'

export type LiveViewProps = { home: Home; fetchedAt: number }

export const LiveView = ({ home, fetchedAt }: LiveViewProps) => {
  const { guild } = useGuild()
  const trios = home.teams.filter((team) => team.trioInGame).length
  return (
    <div className="grid gap-8">
      <Section title="Cycles en cours" description={home.cycles.length === 0 ? undefined : 'Le prochain wipe d’abord.'}>
        {home.cycles.length === 0 ? (
          <EmptyState title="Aucun cycle en cours">
            Un Lead déclare le serveur du clan depuis la page Cycles ou avec <code>/cycle ouvrir</code>.
          </EmptyState>
        ) : (
          <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
            {home.cycles.map((cycle) => (
              <CycleCard key={cycle.id} guildId={guild.id} cycle={cycle} fetchedAt={fetchedAt} />
            ))}
          </div>
        )}
      </Section>
      <Section
        title="Équipes en jeu"
        description={
          trios > 0
            ? `${plural(trios, 'trio', 'trios')} en jeu (trois membres d’une équipe, remplaçants compris)`
            : undefined
        }
      >
        <TeamsInGame teams={home.teams} />
      </Section>
      <Section title="Qui est en jeu" description={plural(home.inGame.length, 'membre', 'membres')}>
        {home.inGame.length === 0 ? (
          <EmptyState title="Personne en jeu pour l’instant" icon={<Gamepad2 className="size-6" aria-hidden />}>
            Les membres qui ont lié leur compte Steam apparaissent ici dès qu’ils lancent ROB RUN.
          </EmptyState>
        ) : (
          <PlayersInGame players={home.inGame} />
        )}
      </Section>
    </div>
  )
}
