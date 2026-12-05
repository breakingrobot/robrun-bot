import { Link } from '@tanstack/react-router'

import type { MemberSheet } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { Card } from '@/atoms/Card'
import { formatDuration } from '@/lib/format'
import { useGuild } from '@/lib/guild-context'
import { EmptyState } from '@/molecules/EmptyState'
import { MemberAvatar } from '@/molecules/MemberAvatar'
import { PageHeader } from '@/molecules/PageHeader'
import { PresenceBadge } from '@/molecules/PresenceBadge'
import { Section } from '@/molecules/Section'
import { StatCard } from '@/molecules/StatCard'
import { StatGrid } from '@/molecules/StatGrid'
import { TeamDot } from '@/molecules/TeamDot'
import { PlaytimeChart } from '@/pages/profile/PlaytimeChart'
import { SlotCard } from '@/pages/profile/SlotCard'
import { SteamCard } from '@/pages/profile/SteamCard'
import { SteamTotals } from '@/pages/profile/SteamTotals'

export type ProfileViewProps = { sheet: MemberSheet }

export const ProfileView = ({ sheet }: ProfileViewProps) => {
  const { guild } = useGuild()
  const total = sheet.playtimeByDay.reduce((sum, item) => sum + item.seconds, 0)
  const week = sheet.playtimeByDay.slice(-7).reduce((sum, item) => sum + item.seconds, 0)
  const played = sheet.playtimeByDay.filter((item) => item.seconds > 0).length
  return (
    <>
      <PageHeader
        title={
          <span className="flex items-center gap-3">
            <MemberAvatar member={sheet.member} className="size-9" />
            <span className="truncate">{sheet.me ? 'Ma fiche' : sheet.member.name}</span>
          </span>
        }
        description={sheet.me ? `${sheet.member.name} · ${guild.name}` : guild.name}
        actions={<PresenceBadge presence={sheet.presence} />}
      />
      <div className="grid gap-8">
        <div className="grid gap-4 lg:grid-cols-2">
          {/* Clés : un autre membre, ou un créneau changé ailleurs, repart de champs neufs. */}
          <SteamCard key={sheet.member.id} sheet={sheet} />
          <SlotCard key={`${sheet.member.id}:${sheet.slot ?? ''}`} sheet={sheet} />
        </div>
        <Section title="Équipes en cours">
          {sheet.teams.length === 0 ? (
            <EmptyState title="Dans aucune équipe pour les cycles en cours" />
          ) : (
            <Card className="py-0">
              <ul className="divide-y">
                {sheet.teams.map((team) => (
                  <li key={team.teamId} className="flex flex-wrap items-center gap-2 px-4 py-2.5 text-sm">
                    <TeamDot color={team.color} />
                    <Link
                      to="/serveurs/$guildId/equipes"
                      params={{ guildId: guild.id }}
                      search={{ cycle: team.cycleId }}
                      className="tap rounded-sm font-medium text-ink hover:text-brand hover:underline"
                    >
                      {team.name}
                    </Link>
                    <span className="text-ink-subtle">{team.serverId}</span>
                    <span className="ml-auto flex gap-1">
                      {team.captain && <Badge variant="warning">Capitaine</Badge>}
                      <Badge variant="neutral">{team.role === 'titulaire' ? 'Titulaire' : 'Remplaçant'}</Badge>
                    </span>
                  </li>
                ))}
              </ul>
            </Card>
          )}
        </Section>
        <Section
          title="Temps de jeu"
          description="Mesuré par le bot sur les 30 derniers jours (jour de Paris) ; temps total relevé sur Steam chaque jour."
        >
          {sheet.steam ? (
            <>
              <StatGrid className="mb-4">
                <StatCard label="7 derniers jours" value={formatDuration(week)} />
                <StatCard label="30 derniers jours" value={formatDuration(total)} />
                <StatCard label="Jours joués" value={`${played} / 30`} />
              </StatGrid>
              <Card className="mb-4 px-4 py-3">
                <PlaytimeChart days={sheet.playtimeByDay} />
              </Card>
              <SteamTotals reading={sheet.steamPlaytime} me={sheet.me} />
            </>
          ) : (
            <EmptyState title="Temps de jeu inconnu">
              {sheet.linked
                ? 'Ce compte est masqué aux autres membres.'
                : 'Aucun compte Steam lié : le bot ne voit pas les parties.'}
            </EmptyState>
          )}
        </Section>
      </div>
    </>
  )
}
