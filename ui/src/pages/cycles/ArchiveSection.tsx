import { Link } from '@tanstack/react-router'

import type { CycleSummary, Page } from '@/api/types'
import { Card } from '@/atoms/Card'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/atoms/Table'
import { cycleTitle } from '@/lib/clan'
import { formatDate } from '@/lib/format'
import { useGuild } from '@/lib/guild-context'
import { EmptyState } from '@/molecules/EmptyState'
import { MobileCard, MobileCards } from '@/molecules/MobileCards'
import { Pagination } from '@/molecules/Pagination'
import { Section } from '@/molecules/Section'

export type ArchiveSectionProps = { archive: Page<CycleSummary>; onPage: (page: number) => void }

/** Cycles clos, le plus récent d'abord. */
export const ArchiveSection = ({ archive, onPage }: ArchiveSectionProps) => {
  const { guild } = useGuild()
  const link = (cycle: CycleSummary) => (
    <Link
      to="/serveurs/$guildId/cycles/$cycleId"
      params={{ guildId: guild.id, cycleId: cycle.id }}
      className="tap rounded-sm font-medium text-ink hover:text-brand hover:underline"
    >
      {cycleTitle(cycle)}
    </Link>
  )
  return (
    <Section title="Archive" description="Cycles clos, le plus récent d’abord.">
      {archive.total === 0 ? (
        <EmptyState title="Aucun cycle clos pour l’instant" />
      ) : (
        <>
          <Card className="hidden py-0 sm:flex">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Serveur de jeu</TableHead>
                  <TableHead>Ouverture</TableHead>
                  <TableHead>Wipe</TableHead>
                  <TableHead>Clos le</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {archive.items.map((cycle) => (
                  <TableRow key={cycle.id}>
                    <TableCell>{link(cycle)}</TableCell>
                    <TableCell>{formatDate(cycle.openedAt)}</TableCell>
                    <TableCell>{formatDate(cycle.wipeAt)}</TableCell>
                    <TableCell>{cycle.closedAt ? formatDate(cycle.closedAt) : '—'}</TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </Card>
          <MobileCards label="Cycles clos">
            {archive.items.map((cycle) => (
              <MobileCard
                key={cycle.id}
                title={link(cycle)}
                fields={[
                  { label: 'Ouverture', value: formatDate(cycle.openedAt) },
                  { label: 'Wipe', value: formatDate(cycle.wipeAt) },
                ]}
              />
            ))}
          </MobileCards>
          <Pagination page={archive.page} pageSize={archive.pageSize} total={archive.total} onPage={onPage} />
        </>
      )}
    </Section>
  )
}
