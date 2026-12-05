import { useNavigate } from '@tanstack/react-router'

import type { Cycles } from '@/api/types'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { EmptyState } from '@/molecules/EmptyState'
import { Section } from '@/molecules/Section'
import { CycleCard } from '@/organisms/CycleCard'
import { ArchiveSection } from '@/pages/cycles/ArchiveSection'
import { CycleStaffActions } from '@/pages/cycles/CycleStaffActions'
import { GoalsSection } from '@/pages/cycles/GoalsSection'
import { VoteSection } from '@/pages/cycles/VoteSection'

export type CyclesViewProps = { data: Cycles; fetchedAt: number }

export const CyclesView = ({ data, fetchedAt }: CyclesViewProps) => {
  const { guild } = useGuild()
  const navigate = useNavigate({ from: '/serveurs/$guildId/cycles/' })
  const goalOf = (day: number | null) => data.goals.find((goal) => goal.day === day)?.text
  return (
    <div className="grid gap-8">
      <Section title="Cycles en cours" description="Un cycle par serveur de jeu, du lancement au wipe.">
        {data.active.length === 0 ? (
          <EmptyState title="Aucun cycle en cours">
            {hasPerm(guild, 'cycle.gerer')
              ? 'Déclarez le serveur du clan avec « Ouvrir un cycle ».'
              : 'Un Lead déclare le serveur du clan au lancement du cycle.'}
          </EmptyState>
        ) : (
          <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
            {data.active.map((cycle) => (
              <CycleCard key={cycle.id} guildId={guild.id} cycle={cycle} fetchedAt={fetchedAt} goal={goalOf(cycle.day)}>
                {hasPerm(guild, 'cycle.gerer') && <CycleStaffActions guildId={guild.id} cycle={cycle} />}
              </CycleCard>
            ))}
          </div>
        )}
      </Section>
      <div className="grid gap-8 lg:grid-cols-2">
        <GoalsSection goals={data.goals} canEdit={hasPerm(guild, 'cycle.objectifs')} />
        <VoteSection vote={data.vote} canVote={hasPerm(guild, 'cycle.voter')} />
      </div>
      <ArchiveSection archive={data.archive} onPage={(page) => void navigate({ search: { page } })} />
    </div>
  )
}
