// Mes absences : une période déclarée compte absent d'office sur les ops prévues ces jours-là ; on peut
// toujours répondre autrement sur une op.

import { useQuery } from '@tanstack/react-query'
import { CalendarOff, Trash2 } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { myAbsencesQuery, useCreateAbsence, useDeleteAbsence } from '@/api/queries-ops'
import { Button } from '@/atoms/Button'
import { Input } from '@/atoms/Input'
import { todayParis } from '@/lib/format'
import { absencePeriod } from '@/lib/ops'
import { Field } from '@/molecules/Field'
import { QueryError } from '@/molecules/QueryError'
import { Section } from '@/molecules/Section'

const REASON_MAX = 100

export type AbsencesSectionProps = { guildId: string }

export const AbsencesSection = ({ guildId }: AbsencesSectionProps) => {
  const query = useQuery(myAbsencesQuery(guildId))
  const create = useCreateAbsence(guildId)
  const remove = useDeleteAbsence(guildId)
  const [startsOn, setStartsOn] = useState(todayParis())
  const [endsOn, setEndsOn] = useState('')
  const [reason, setReason] = useState('')
  const [error, setError] = useState<string | null>(null)

  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (!startsOn) return setError('Indiquez le premier jour.')
    if (endsOn && endsOn < startsOn) return setError('Le dernier jour est avant le premier.')
    setError(null)
    create.mutate(
      { startsOn, endsOn: endsOn || null, reason: reason.trim() || null },
      {
        onSuccess: () => {
          setEndsOn('')
          setReason('')
        },
      },
    )
  }

  return (
    <Section
      id="absences"
      title="Mes absences"
      description="Les ops prévues ces jours-là vous comptent absent ; vous pouvez toujours répondre autrement."
    >
      <div className="grid gap-4 rounded-xl border bg-card px-4 py-3 shadow-xs">
        <form className="grid items-end gap-3 sm:grid-cols-[auto_auto_1fr_auto]" onSubmit={submit} noValidate>
          <Field label="Premier jour" error={error}>
            {(props) => (
              <Input {...props} type="date" value={startsOn} onChange={(event) => setStartsOn(event.target.value)} />
            )}
          </Field>
          <Field label="Dernier jour" hint="Vide : un seul jour.">
            {(props) => (
              <Input {...props} type="date" value={endsOn} onChange={(event) => setEndsOn(event.target.value)} />
            )}
          </Field>
          <Field label="Motif (facultatif)" hint="Visible des lieutenants.">
            {(props) => (
              <Input
                {...props}
                value={reason}
                maxLength={REASON_MAX}
                onChange={(event) => setReason(event.target.value)}
              />
            )}
          </Field>
          <Button type="submit" size="sm" disabled={create.isPending} className="sm:mb-5">
            <CalendarOff aria-hidden /> Déclarer
          </Button>
        </form>
        {query.isError ? (
          <QueryError error={query.error} retry={() => void query.refetch()} />
        ) : query.data && query.data.items.length > 0 ? (
          <ul className="grid gap-2">
            {query.data.items.map((absence) => (
              <li key={absence.id} className="flex flex-wrap items-center justify-between gap-2 text-sm">
                <span>
                  Absent {absencePeriod(absence)}
                  {absence.reason && <span className="text-ink-muted"> · {absence.reason}</span>}
                </span>
                <Button
                  size="sm"
                  variant="ghost"
                  disabled={remove.isPending}
                  onClick={() => remove.mutate(absence.id)}
                  aria-label={`Retirer l’absence ${absencePeriod(absence)}`}
                >
                  <Trash2 aria-hidden /> Retirer
                </Button>
              </li>
            ))}
          </ul>
        ) : (
          query.data && <p className="text-sm text-ink-muted">Aucune absence en cours ou à venir.</p>
        )}
      </div>
    </Section>
  )
}
