import { BadgeCheck, EyeOff } from 'lucide-react'

import type { MemberRow } from '@/api/types'
import { Card } from '@/atoms/Card'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/atoms/Table'
import { formatDuration, formatRelative } from '@/lib/format'
import { MemberName } from '@/molecules/MemberName'
import { MobileCard, MobileCards } from '@/molecules/MobileCards'
import { PresenceBadge } from '@/molecules/PresenceBadge'

const Steam = ({ row, staff }: { row: MemberRow; staff: boolean }) => {
  if (row.steam) {
    return (
      <span className="inline-flex min-w-0 items-center gap-1.5">
        <a
          href={row.steam.profileUrl}
          target="_blank"
          rel="noreferrer"
          className="tap truncate rounded-sm hover:text-brand hover:underline"
        >
          {row.steam.personaName ?? row.steam.steamId}
        </a>
        {row.steam.verified && (
          <BadgeCheck className="size-3.5 shrink-0 text-staff" aria-label="Lié par la connexion Steam" />
        )}
        {row.steam.hidden && (
          <EyeOff className="size-3.5 shrink-0 text-ink-subtle" aria-label="Masqué aux autres membres" />
        )}
      </span>
    )
  }
  if (row.linked === false) return <span className="text-danger">{staff ? 'Non lié' : '—'}</span>
  return <span className="text-ink-subtle">{row.linked === true ? 'Masqué' : '—'}</span>
}

const lastSession = (row: MemberRow) => {
  if (row.presence?.state === 'ingame') return 'En jeu'
  if (row.lastSessionAt) return formatRelative(row.lastSessionAt)
  return row.steam ? 'Jamais vu en jeu' : '—'
}

const week = (row: MemberRow) => (row.playtimeWeek === null ? '—' : formatDuration(row.playtimeWeek))

export type MembersTableProps = { rows: MemberRow[]; sheets: string | undefined; staff: boolean }

export const MembersTable = ({ rows, sheets, staff }: MembersTableProps) => (
  <>
    <Card className="hidden py-0 sm:flex">
      <Table>
        <TableHeader>
          <TableRow>
            <TableHead>Membre</TableHead>
            <TableHead>Compte Steam</TableHead>
            <TableHead>État</TableHead>
            <TableHead className="text-right">7 derniers jours</TableHead>
            <TableHead className="text-right">Dernière session</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {rows.map((row) => (
            <TableRow key={row.member.id}>
              <TableCell>
                <MemberName member={row.member} guildId={sheets} />
              </TableCell>
              <TableCell className="max-w-56">
                <Steam row={row} staff={staff} />
              </TableCell>
              <TableCell>
                <PresenceBadge presence={row.presence} />
              </TableCell>
              <TableCell className="text-right tabular-nums">{week(row)}</TableCell>
              <TableCell className="text-right">{lastSession(row)}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </Card>
    <MobileCards label="Membres">
      {rows.map((row) => (
        <MobileCard
          key={row.member.id}
          title={<MemberName member={row.member} guildId={sheets} />}
          aside={<PresenceBadge presence={row.presence} />}
          fields={[
            { label: 'Steam', value: <Steam row={row} staff={staff} /> },
            { label: '7 derniers jours', value: week(row) },
            { label: 'Dernière session', value: lastSession(row) },
          ]}
        />
      ))}
    </MobileCards>
  </>
)
