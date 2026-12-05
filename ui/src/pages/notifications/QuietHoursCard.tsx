// Heures de silence de la personne connectée (heure de Paris) : rien n'arrive pendant ce créneau, sauf les rappels
// d'op où elle vient.

import { Moon } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useSetQuietHours } from '@/api/queries-notifications'
import type { QuietHoursView } from '@/api/types'
import { Button } from '@/atoms/Button'
import { Card, CardContent } from '@/atoms/Card'
import { Input } from '@/atoms/Input'
import { quietError } from '@/lib/notifications'
import { Field } from '@/molecules/Field'

export type QuietHoursCardProps = { guildId: string; quiet: QuietHoursView | null; disabled: boolean }

export const QuietHoursCard = ({ guildId, quiet, disabled }: QuietHoursCardProps) => {
  const mutation = useSetQuietHours(guildId)
  const [draft, setDraft] = useState<QuietHoursView>(quiet ?? { start: '23:00', end: '07:30' })
  const [error, setError] = useState<string | null>(null)
  const submit = (event: FormEvent) => {
    event.preventDefault()
    const problem = quietError(draft.start, draft.end)
    setError(problem)
    if (!problem) mutation.mutate({ start: draft.start.trim(), end: draft.end.trim() })
  }
  const busy = disabled || mutation.isPending
  return (
    <Card>
      <CardContent>
        <p className="mb-4 flex items-center gap-2 text-sm text-ink-muted">
          <Moon className="size-4 shrink-0" aria-hidden />
          {quiet
            ? `Silence de ${quiet.start} à ${quiet.end} (heure de Paris).`
            : 'Aucune heure de silence : vous pouvez être prévenu à toute heure.'}
        </p>
        <form className="grid gap-4" onSubmit={submit} noValidate>
          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Début" hint="HH:MM, heure de Paris">
              {(props) => (
                <Input
                  {...props}
                  inputMode="numeric"
                  maxLength={5}
                  value={draft.start}
                  disabled={busy}
                  onChange={(event) => setDraft({ ...draft, start: event.target.value })}
                />
              )}
            </Field>
            <Field label="Fin" hint="Exclue ; peut passer minuit">
              {(props) => (
                <Input
                  {...props}
                  inputMode="numeric"
                  maxLength={5}
                  value={draft.end}
                  disabled={busy}
                  onChange={(event) => setDraft({ ...draft, end: event.target.value })}
                />
              )}
            </Field>
          </div>
          {error && (
            <p className="text-sm text-danger" role="alert">
              {error}
            </p>
          )}
          <div className="flex flex-wrap gap-2">
            <Button type="submit" disabled={busy}>
              Enregistrer
            </Button>
            {quiet && (
              <Button type="button" variant="outline" disabled={busy} onClick={() => mutation.mutate(null)}>
                Retirer le silence
              </Button>
            )}
          </div>
        </form>
      </CardContent>
    </Card>
  )
}
