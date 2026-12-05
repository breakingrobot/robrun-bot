import type { CycleDetail } from '@/api/types'
import { Card } from '@/atoms/Card'
import { WIPE_SOURCES } from '@/lib/clan'
import { formatDuration, plural } from '@/lib/format'
import { hasPerm } from '@/lib/guild'
import { useGuild } from '@/lib/guild-context'
import { Countdown } from '@/molecules/Countdown'
import { EmptyState } from '@/molecules/EmptyState'
import { MemberName } from '@/molecules/MemberName'
import { Section } from '@/molecules/Section'
import { StatCard } from '@/molecules/StatCard'
import { StatGrid } from '@/molecules/StatGrid'
import { TeamSummary } from '@/pages/cycles/TeamSummary'

export type CycleDetailViewProps = { detail: CycleDetail; fetchedAt: number }

export const CycleDetailView = ({ detail, fetchedAt }: CycleDetailViewProps) => {
  const { guild } = useGuild()
  const { cycle } = detail
  const sheets = hasPerm(guild, 'membre.fiche') ? guild.id : undefined
  const longest = detail.playtime[0]?.seconds ?? 0
  const total = detail.playtime.reduce((sum, item) => sum + item.seconds, 0)
  return (
    <div className="grid gap-8">
      <StatGrid>
        <StatCard
          label={cycle.closedAt ? 'Cycle' : 'Wipe dans'}
          value={cycle.closedAt ? 'Clos' : <Countdown secondsLeft={cycle.secondsLeft} fetchedAt={fetchedAt} />}
          hint={WIPE_SOURCES[cycle.wipeSource]}
        />
        <StatCard label="Jour" value={cycle.day === null ? '—' : `${cycle.day} / 7`} />
        <StatCard
          label="Équipes"
          value={detail.teams.length}
          hint={plural(detail.teams.filter((team) => team.full).length, 'trio complet', 'trios complets')}
        />
        <StatCard
          label="Temps de jeu du clan"
          value={formatDuration(total)}
          hint={plural(detail.playtime.length, 'membre', 'membres')}
        />
      </StatGrid>
      {detail.goals.length > 0 && (
        <Section title="Objectifs">
          <Card className="py-0">
            <ul className="divide-y">
              {detail.goals.map((goal) => (
                <li key={goal.day} className="flex gap-3 px-4 py-2.5 text-sm">
                  <span
                    className={
                      cycle.day === goal.day
                        ? 'w-14 shrink-0 font-semibold text-brand'
                        : 'w-14 shrink-0 text-ink-subtle'
                    }
                  >
                    Jour {goal.day}
                  </span>
                  <span className="text-ink">{goal.text}</span>
                </li>
              ))}
            </ul>
          </Card>
        </Section>
      )}
      <Section title="Équipes">
        {detail.teams.length === 0 ? (
          <EmptyState title="Aucune équipe dans ce cycle" />
        ) : (
          <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
            {detail.teams.map((team) => (
              <TeamSummary key={team.id} team={team} sheets={sheets} />
            ))}
          </div>
        )}
      </Section>
      <Section
        title="Temps de jeu"
        description="Sur le cycle, le plus long d’abord. Les comptes masqués n’y figurent pas."
      >
        {detail.playtime.length === 0 ? (
          <EmptyState title="Personne n’a encore joué sur ce cycle" />
        ) : (
          <Card className="py-0">
            <ol className="divide-y">
              {detail.playtime.map((item, index) => (
                <li key={item.member.id} className="flex items-center gap-3 px-4 py-2">
                  <span className="w-6 text-right text-sm text-ink-subtle tabular-nums">{index + 1}</span>
                  <MemberName member={item.member} guildId={sheets} className="w-40 shrink-0 sm:w-52" />
                  <div
                    className="hidden h-2 flex-1 overflow-hidden rounded-full bg-surface-sunken sm:block"
                    aria-hidden
                  >
                    <div
                      className="h-full rounded-full bg-brand"
                      style={{ width: `${longest === 0 ? 0 : (item.seconds / longest) * 100}%` }}
                    />
                  </div>
                  <span className="ml-auto text-sm text-ink tabular-nums">{formatDuration(item.seconds)}</span>
                </li>
              ))}
            </ol>
          </Card>
        )}
      </Section>
    </div>
  )
}
