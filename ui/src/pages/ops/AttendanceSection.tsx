// Assiduité aux ops closes (annulées exclues) et absences déclarées de tout le clan (`op.assiduite`).

import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'

import { attendanceQuery } from '@/api/queries-ops'
import type { AttendanceRow } from '@/api/types'
import { Card } from '@/atoms/Card'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/atoms/Table'
import { ToggleGroup, ToggleGroupItem } from '@/atoms/ToggleGroup'
import { formatPercent, plural } from '@/lib/format'
import { absencePeriod } from '@/lib/ops'
import { attendanceTone, toneClass } from '@/lib/tone'
import { cn } from '@/lib/utils'
import { MemberName } from '@/molecules/MemberName'
import { MobileCard, MobileCards } from '@/molecules/MobileCards'
import { QueryError } from '@/molecules/QueryError'
import { Section } from '@/molecules/Section'
import { TableSkeleton } from '@/molecules/TableSkeleton'

export const ATTENDANCE_PERIODS = [7, 30, 90] as const

const Rate = ({ rate }: { rate: number | null }) =>
  rate === null ? (
    <span className="text-ink-subtle">—</span>
  ) : (
    <span className={cn('font-medium tabular-nums', toneClass[attendanceTone(rate)])}>{formatPercent(rate)}</span>
  )

/** Les moins assidus d'abord, puis par nom. */
const byRate = (rows: AttendanceRow[]) =>
  rows.toSorted((a, b) => (a.rate ?? 101) - (b.rate ?? 101) || a.member.name.localeCompare(b.member.name, 'fr'))

export type AttendanceSectionProps = {
  guildId: string
  /** Lien vers les fiches (`membre.fiche`). */
  sheets: string | undefined
}

export const AttendanceSection = ({ guildId, sheets }: AttendanceSectionProps) => {
  const [days, setDays] = useState<number>(30)
  const query = useQuery(attendanceQuery(guildId, days))
  const rows = query.data ? byRate(query.data.rows) : []
  return (
    <Section
      id="assiduite"
      title="Assiduité"
      description={
        query.data
          ? `${plural(query.data.ops, 'op close', 'ops closes')} sur ${query.data.days} jours, annulées exclues.`
          : 'Ops closes de la période, annulées exclues.'
      }
      actions={
        <ToggleGroup
          type="single"
          value={String(days)}
          onValueChange={(value) => {
            if (value) setDays(Number(value))
          }}
          aria-label="Période"
        >
          {ATTENDANCE_PERIODS.map((period) => (
            <ToggleGroupItem key={period} value={String(period)}>
              {period} j
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
      }
    >
      {query.isPending ? (
        <TableSkeleton rows={5} />
      ) : query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <>
          <Card className="hidden py-0 sm:flex">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Membre</TableHead>
                  <TableHead className="text-right">Présent</TableHead>
                  <TableHead className="text-right">Retard</TableHead>
                  <TableHead className="text-right">Absent</TableHead>
                  <TableHead className="text-right">Sans réponse</TableHead>
                  <TableHead className="text-right">Venu</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {rows.map((row) => (
                  <TableRow key={row.member.id}>
                    <TableCell>
                      <MemberName member={row.member} guildId={sheets} />
                    </TableCell>
                    <TableCell className="text-right tabular-nums">{row.present}</TableCell>
                    <TableCell className="text-right tabular-nums">{row.retard}</TableCell>
                    <TableCell className="text-right tabular-nums">{row.absent}</TableCell>
                    <TableCell className="text-right tabular-nums">{row.unanswered}</TableCell>
                    <TableCell className="text-right">
                      <Rate rate={row.rate} />
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </Card>
          <MobileCards label="Assiduité">
            {rows.map((row) => (
              <MobileCard
                key={row.member.id}
                title={<MemberName member={row.member} guildId={sheets} />}
                aside={<Rate rate={row.rate} />}
                fields={[
                  { label: 'Présent · retard', value: `${row.present} · ${row.retard}` },
                  { label: 'Absent · sans réponse', value: `${row.absent} · ${row.unanswered}` },
                ]}
              />
            ))}
          </MobileCards>
          <h3 className="mt-6 mb-2 text-sm font-semibold text-ink">Absences déclarées</h3>
          {query.data.absences.length === 0 ? (
            <p className="text-sm text-ink-muted">Aucune absence en cours ou à venir.</p>
          ) : (
            <ul className="grid gap-1.5 text-sm">
              {query.data.absences.map((absence) => (
                <li key={absence.id}>
                  <span className="font-medium text-ink">{absence.member.name}</span> absent {absencePeriod(absence)}
                  {absence.reason && <span className="text-ink-muted"> · {absence.reason}</span>}
                </li>
              ))}
            </ul>
          )}
        </>
      )}
    </Section>
  )
}
