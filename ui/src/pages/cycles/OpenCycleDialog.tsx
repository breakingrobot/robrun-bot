// « Ouvrir un cycle » : serveur de jeu du clan, ouverture (wipe = ouverture + 7 jours) ou wipe saisi.

import { CalendarPlus } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useOpenCycle } from '@/api/queries-clan'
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
import { fromLocalInput } from '@/lib/clan'
import { Field } from '@/molecules/Field'

type Errors = Partial<Record<'server' | 'times', string>>

export type OpenCycleDialogProps = { guildId: string }

export const OpenCycleDialog = ({ guildId }: OpenCycleDialogProps) => {
  const [open, setOpen] = useState(false)
  const [server, setServer] = useState('')
  const [name, setName] = useState('')
  const [openedAt, setOpenedAt] = useState('')
  const [wipeAt, setWipeAt] = useState('')
  const [errors, setErrors] = useState<Errors>({})
  const mutation = useOpenCycle(guildId)

  const reset = () => {
    setServer('')
    setName('')
    setOpenedAt('')
    setWipeAt('')
    setErrors({})
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const opened = fromLocalInput(openedAt)
    const wipe = fromLocalInput(wipeAt)
    const next: Errors = {}
    if (!server.trim()) next.server = 'Identifiant du serveur de jeu, par exemple « EU-0 1810 ».'
    if (!opened && !wipe) next.times = 'Indiquez l’ouverture du serveur ou l’heure du wipe.'
    setErrors(next)
    if (Object.keys(next).length > 0) return
    mutation.mutate(
      { serverId: server.trim(), serverName: name.trim() || null, openedAt: opened, wipeAt: wipe },
      {
        onSuccess: () => {
          setOpen(false)
          reset()
        },
      },
    )
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setOpen(next)
        if (!next) reset()
      }}
    >
      <DialogTrigger asChild>
        <Button size="sm">
          <CalendarPlus aria-hidden /> Ouvrir un cycle
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Ouvrir un cycle</DialogTitle>
          <DialogDescription>
            Le serveur de jeu du clan pour la semaine. Le wipe est calculé (ouverture + 7 jours) sauf si vous le
            saisissez.
          </DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={submit} noValidate>
          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Serveur de jeu" error={errors.server} hint="« EU-0 1810 », « eu-01810 »…">
              {(props) => <Input {...props} value={server} onChange={(event) => setServer(event.target.value)} />}
            </Field>
            <Field label="Nom (facultatif)" hint="Deux mots, comme en jeu.">
              {(props) => (
                <Input {...props} value={name} maxLength={40} onChange={(event) => setName(event.target.value)} />
              )}
            </Field>
            <Field label="Ouverture" error={errors.times}>
              {(props) => (
                <Input
                  {...props}
                  type="datetime-local"
                  value={openedAt}
                  onChange={(event) => setOpenedAt(event.target.value)}
                />
              )}
            </Field>
            <Field label="Wipe (facultatif)" hint="Prime sur le calcul.">
              {(props) => (
                <Input
                  {...props}
                  type="datetime-local"
                  value={wipeAt}
                  onChange={(event) => setWipeAt(event.target.value)}
                />
              )}
            </Field>
          </div>
          <DialogFooter>
            <Button type="submit" disabled={mutation.isPending}>
              Ouvrir le cycle
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
