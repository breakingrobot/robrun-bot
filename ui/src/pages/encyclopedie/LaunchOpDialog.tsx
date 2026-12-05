// « Lancer en op » : crée une op de braquage au nom du braquage (`op.creer`), comme le bouton de Discord.
// Le serveur de jeu n'est demandé que si plusieurs cycles sont en cours (liste lue sur le tableau des ops).

import { useQuery } from '@tanstack/react-query'
import { CalendarPlus } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { opsQuery, useCreateOp } from '@/api/queries-ops'
import type { FicheView } from '@/api/types'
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
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/atoms/Select'
import { todayParis } from '@/lib/format'
import { Field } from '@/molecules/Field'

const TITLE_MAX = 60

type Errors = Partial<Record<'time' | 'cycle', string>>

export const LaunchOpDialog = ({ guildId, heist }: { guildId: string; heist: FicheView }) => {
  const [open, setOpen] = useState(false)
  const [date, setDate] = useState(todayParis)
  const [time, setTime] = useState('')
  const [title, setTitle] = useState(heist.name.slice(0, TITLE_MAX))
  const [cycleId, setCycleId] = useState('')
  const [errors, setErrors] = useState<Errors>({})
  const board = useQuery({ ...opsQuery(guildId), enabled: open })
  const cycles = board.data?.cycles ?? []
  const mutation = useCreateOp(guildId)

  const change = (next: boolean) => {
    setOpen(next)
    if (next) {
      setDate(todayParis())
      setTime('')
      setTitle(heist.name.slice(0, TITLE_MAX))
      setErrors({})
    }
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const next: Errors = {}
    if (!/^\d{1,2}:\d{2}$/u.test(time)) next.time = 'Heure de Paris, par exemple 21:00.'
    if (cycles.length > 1 && !cycleId) next.cycle = 'Choisissez le serveur de jeu de l’op.'
    setErrors(next)
    if (Object.keys(next).length > 0) return
    mutation.mutate(
      {
        kind: 'braquage',
        title: title.trim() || heist.name.slice(0, TITLE_MAX),
        date: date || null,
        time,
        size: null,
        cycleId: cycleId || null,
      },
      { onSuccess: () => setOpen(false) },
    )
  }

  return (
    <Dialog open={open} onOpenChange={change}>
      <DialogTrigger asChild>
        <Button size="sm">
          <CalendarPlus aria-hidden /> Lancer en op
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Braquage : {heist.name}</DialogTitle>
          <DialogDescription>
            L’op est publiée dans le salon des ops ; chacun y répond comme d’habitude.
            {heist.material.length > 0 ? ` Matériel : ${heist.material.join(', ')}.` : ''}
          </DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={submit} noValidate>
          <Field label="Titre">
            {(props) => (
              <Input
                {...props}
                maxLength={TITLE_MAX}
                value={title}
                onChange={(event) => setTitle(event.target.value)}
              />
            )}
          </Field>
          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Jour" hint="Heure de Paris.">
              {(props) => (
                <Input {...props} type="date" value={date} onChange={(event) => setDate(event.target.value)} />
              )}
            </Field>
            <Field label="Heure de début" error={errors.time}>
              {(props) => (
                <Input {...props} placeholder="21:00" value={time} onChange={(event) => setTime(event.target.value)} />
              )}
            </Field>
          </div>
          {cycles.length > 1 && (
            <Field label="Serveur de jeu" error={errors.cycle}>
              {(props) => (
                <Select value={cycleId} onValueChange={setCycleId}>
                  <SelectTrigger {...props}>
                    <SelectValue placeholder="Choisir" />
                  </SelectTrigger>
                  <SelectContent>
                    {cycles.map((cycle) => (
                      <SelectItem key={cycle.id} value={cycle.id}>
                        {cycle.label}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              )}
            </Field>
          )}
          <DialogFooter>
            {/* Le serveur de jeu n'est demandé qu'une fois les cycles en cours connus. */}
            <Button type="submit" disabled={mutation.isPending || board.isPending}>
              Créer l’op
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
