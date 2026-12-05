// Fonder une équipe (vous en êtes titulaire et capitaine) ou modifier son nom et sa couleur.

import { Plus } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import type { TeamView } from '@/api/types'
import { Button } from '@/atoms/Button'
import { Checkbox } from '@/atoms/Checkbox'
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
import { Label } from '@/atoms/Label'
import { colorHex, colorInt, LIMITS } from '@/lib/clan'
import { Field } from '@/molecules/Field'
import { useBoard } from '@/pages/equipes/board-context'

const DEFAULT_COLOR = '#e67e22'

export type TeamDialogProps =
  | { mode: 'create' }
  | { mode: 'edit'; team: TeamView; open: boolean; onOpenChange: (open: boolean) => void }

export const TeamDialog = (props: TeamDialogProps) => {
  const { act, pending } = useBoard()
  const team = props.mode === 'edit' ? props.team : null
  const [ownOpen, setOwnOpen] = useState(false)
  const open = props.mode === 'edit' ? props.open : ownOpen
  const setOpen = props.mode === 'edit' ? props.onOpenChange : setOwnOpen
  const [name, setName] = useState(team?.name ?? '')
  const [color, setColor] = useState(colorHex(team?.color ?? null) ?? DEFAULT_COLOR)
  const [colored, setColored] = useState(team ? team.color !== null : true)
  const [error, setError] = useState<string | null>(null)

  const reset = () => {
    setName(team?.name ?? '')
    setColor(colorHex(team?.color ?? null) ?? DEFAULT_COLOR)
    setColored(team ? team.color !== null : true)
    setError(null)
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const trimmed = name.trim()
    if (!trimmed) {
      setError('Donnez un nom à l’équipe.')
      return
    }
    const body = { name: trimmed, color: colored ? colorInt(color) : null }
    act(team ? { kind: 'edit', teamId: team.id, body } : { kind: 'create', body }, () => setOpen(false))
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setOpen(next)
        reset()
      }}
    >
      {props.mode === 'create' && (
        <DialogTrigger asChild>
          <Button size="sm">
            <Plus aria-hidden /> Fonder une équipe
          </Button>
        </DialogTrigger>
      )}
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{team ? `Modifier ${team.name}` : 'Fonder une équipe'}</DialogTitle>
          <DialogDescription>
            {team
              ? 'Le salon et le vocal de l’équipe prennent le nouveau nom.'
              : 'Vous en êtes titulaire et capitaine. Un salon et un vocal d’équipe sont créés sur Discord.'}
          </DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={submit} noValidate>
          <Field label="Nom" error={error} hint={`${LIMITS.teamName} caractères au plus, unique dans le cycle.`}>
            {(fieldProps) => (
              <Input
                {...fieldProps}
                value={name}
                maxLength={LIMITS.teamName}
                onChange={(event) => setName(event.target.value)}
              />
            )}
          </Field>
          <div className="flex items-center gap-3">
            <Checkbox id="equipe-couleur" checked={colored} onCheckedChange={(value) => setColored(value === true)} />
            <Label htmlFor="equipe-couleur">Couleur</Label>
            <input
              type="color"
              aria-label="Couleur de l’équipe"
              value={color}
              disabled={!colored}
              onChange={(event) => setColor(event.target.value)}
              className="h-9 w-14 cursor-pointer rounded-md border bg-transparent disabled:opacity-40"
            />
          </div>
          <DialogFooter>
            <Button type="submit" disabled={pending}>
              {team ? 'Enregistrer' : 'Fonder l’équipe'}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
