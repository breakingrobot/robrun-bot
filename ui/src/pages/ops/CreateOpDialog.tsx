// « Nouvelle op » : type, titre, jour et heure de Paris (heure du combat pour un conflit, pré-remplie avec
// le prochain créneau), effectif, serveur de jeu quand plusieurs cycles sont en cours.

import { CalendarPlus } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useCreateOp } from '@/api/queries-ops'
import type { OpKind, OpsBoard } from '@/api/types'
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
import { formDefaults, sizeLabel } from '@/lib/ops'
import { Field } from '@/molecules/Field'

const TITLE_MAX = 60

type Errors = Partial<Record<'time' | 'size' | 'cycle', string>>

export type CreateOpDialogProps = { guildId: string; board: Pick<OpsBoard, 'kinds' | 'maxSize' | 'cycles'> }

export const CreateOpDialog = ({ guildId, board }: CreateOpDialogProps) => {
  const [first] = board.kinds
  const [open, setOpen] = useState(false)
  const [kind, setKind] = useState<OpKind>(first?.kind ?? 'commerce')
  const [title, setTitle] = useState('')
  const [form, setForm] = useState(() =>
    first ? formDefaults(first, todayParis()) : { date: todayParis(), time: '', size: '' },
  )
  const [cycleId, setCycleId] = useState('')
  const [errors, setErrors] = useState<Errors>({})
  const mutation = useCreateOp(guildId)
  const info = board.kinds.find((item) => item.kind === kind)

  const choose = (next: OpKind) => {
    setKind(next)
    const nextInfo = board.kinds.find((item) => item.kind === next)
    if (nextInfo) setForm(formDefaults(nextInfo, todayParis()))
    setErrors({})
  }

  // Le tableau se relit chaque minute : à l'ouverture, le prochain combat et le jour sont ceux du moment.
  const openWith = (next: boolean) => {
    if (next) {
      choose(kind)
      setTitle('')
    }
    setOpen(next)
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const size = form.size.trim() ? Number(form.size) : null
    const next: Errors = {}
    if (!/^\d{1,2}:\d{2}$/u.test(form.time)) next.time = 'Heure de Paris, par exemple 21:00.'
    if (size !== null && (!Number.isInteger(size) || size < 1 || size > board.maxSize)) {
      next.size = `De 1 à ${board.maxSize} joueurs.`
    }
    if (board.cycles.length > 1 && !cycleId) next.cycle = 'Choisissez le serveur de jeu de l’op.'
    setErrors(next)
    if (Object.keys(next).length > 0) return
    mutation.mutate(
      { kind, title: title.trim() || null, date: form.date || null, time: form.time, size, cycleId: cycleId || null },
      {
        onSuccess: () => setOpen(false),
      },
    )
  }

  return (
    <Dialog open={open} onOpenChange={openWith}>
      <DialogTrigger asChild>
        <Button size="sm">
          <CalendarPlus aria-hidden /> Nouvelle op
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Nouvelle op</DialogTitle>
          <DialogDescription>
            Publiée dans le salon des ops avec son fil ; rappels 1 h et 15 min avant à ceux qui viennent.
          </DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={submit} noValidate>
          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Type">
              {(props) => (
                <Select value={kind} onValueChange={(value) => choose(value as OpKind)}>
                  <SelectTrigger {...props}>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {board.kinds.map((item) => (
                      <SelectItem key={item.kind} value={item.kind}>
                        {item.emoji} {item.label}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              )}
            </Field>
            <Field label="Titre (facultatif)">
              {(props) => (
                <Input
                  {...props}
                  value={title}
                  maxLength={TITLE_MAX}
                  placeholder={info?.label}
                  onChange={(event) => setTitle(event.target.value)}
                />
              )}
            </Field>
            <Field label="Jour" hint="Heure de Paris.">
              {(props) => (
                <Input
                  {...props}
                  type="date"
                  value={form.date}
                  onChange={(event) => setForm({ ...form, date: event.target.value })}
                />
              )}
            </Field>
            <Field
              label={info?.conflict ? 'Heure du combat' : 'Heure de début'}
              hint={info?.conflict ? 'Les phases en découlent.' : undefined}
              error={errors.time}
            >
              {(props) => (
                <Input
                  {...props}
                  type="time"
                  value={form.time}
                  onChange={(event) => setForm({ ...form, time: event.target.value })}
                />
              )}
            </Field>
            <Field label="Effectif" error={errors.size}>
              {(props) =>
                info?.sizes ? (
                  <Select value={form.size} onValueChange={(value) => setForm({ ...form, size: value })}>
                    <SelectTrigger {...props}>
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {info.sizes.map((size) => (
                        <SelectItem key={size} value={String(size)}>
                          {sizeLabel(true, size)}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                ) : (
                  <Input
                    {...props}
                    type="number"
                    min={1}
                    max={board.maxSize}
                    placeholder="Libre"
                    value={form.size}
                    onChange={(event) => setForm({ ...form, size: event.target.value })}
                  />
                )
              }
            </Field>
            {board.cycles.length > 1 && (
              <Field label="Serveur de jeu" error={errors.cycle}>
                {(props) => (
                  <Select value={cycleId} onValueChange={setCycleId}>
                    <SelectTrigger {...props}>
                      <SelectValue placeholder="Choisir…" />
                    </SelectTrigger>
                    <SelectContent>
                      {board.cycles.map((cycle) => (
                        <SelectItem key={cycle.id} value={cycle.id}>
                          {cycle.label}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                )}
              </Field>
            )}
          </div>
          <DialogFooter>
            <Button type="submit" disabled={mutation.isPending}>
              Créer l’op
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
