// Noter un affrontement que ni les alertes raid ni les ops ne disent (`clan.gerer`).

import { Swords } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useAddClanClash } from '@/api/queries-clans'
import type { ClanOutcome } from '@/api/types'
import { Button } from '@/atoms/Button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@/atoms/Dialog'
import { Input } from '@/atoms/Input'
import { ToggleGroup, ToggleGroupItem } from '@/atoms/ToggleGroup'
import { CLASH_NOTE_MAX, checkClash, isOutcome, OUTCOME_LABELS, OUTCOME_ORDER } from '@/lib/clans'
import { todayParis } from '@/lib/format'
import { Field } from '@/molecules/Field'

export type ClashDialogProps = { guildId: string; clanId: string }

export const ClashDialog = ({ guildId, clanId }: ClashDialogProps) => {
  const [open, setOpen] = useState(false)
  const [outcome, setOutcome] = useState<ClanOutcome>('victoire')
  const [date, setDate] = useState('')
  const [time, setTime] = useState('')
  const [note, setNote] = useState('')
  const [error, setError] = useState<string | undefined>()
  const mutation = useAddClanClash(guildId)
  // Chaque refus sous le champ qu'il concerne.
  const noteError = error?.includes('précision') ? error : undefined
  const dateError = noteError ? undefined : error

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const checked = checkClash({ date, time, note }, Date.now())
    if (!checked.ok) {
      setError(checked.error)
      return
    }
    setError(undefined)
    mutation.mutate(
      { clanId, body: { outcome, ...checked.value } },
      {
        onSuccess: () => {
          setOpen(false)
          setDate('')
          setTime('')
          setNote('')
        },
      },
    )
  }

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>
        <Button size="sm" variant="outline">
          <Swords aria-hidden /> Noter
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Noter un affrontement</DialogTitle>
          <DialogDescription>Sans date : maintenant. Date sans heure : midi, heure de Paris.</DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={submit} noValidate>
          <ToggleGroup
            type="single"
            value={outcome}
            onValueChange={(value) => {
              if (isOutcome(value)) setOutcome(value)
            }}
            aria-label="Issue"
          >
            {OUTCOME_ORDER.map((value) => (
              <ToggleGroupItem key={value} value={value}>
                {OUTCOME_LABELS[value]}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Date" error={dateError}>
              {(props) => (
                <Input
                  {...props}
                  type="date"
                  value={date}
                  max={todayParis()}
                  onChange={(e) => setDate(e.target.value)}
                />
              )}
            </Field>
            <Field label="Heure">
              {(props) => <Input {...props} type="time" value={time} onChange={(e) => setTime(e.target.value)} />}
            </Field>
          </div>
          <Field label="Précision (facultatif)" error={noteError}>
            {(props) => (
              <Input
                {...props}
                value={note}
                maxLength={CLASH_NOTE_MAX}
                placeholder="Lieu, effectif…"
                onChange={(e) => setNote(e.target.value)}
              />
            )}
          </Field>
          <DialogFooter>
            <Button type="submit" disabled={mutation.isPending}>
              Noter l’affrontement
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
