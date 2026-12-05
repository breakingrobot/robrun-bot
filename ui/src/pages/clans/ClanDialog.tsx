// Ajouter un clan (`clan.gerer`) ou corriger son nom et son tag. Le statut se choisit à l'ajout avec `clan.statut`,
// sinon le clan entre neutre.

import { Pencil, Plus } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useCreateClan, useEditClan } from '@/api/queries-clans'
import type { ClanStatus, ClanView } from '@/api/types'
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
import { checkClan, isStatus, NAME_MAX, STATUS_LABELS, STATUS_ORDER, TAG_MAX } from '@/lib/clans'
import { Field } from '@/molecules/Field'

export type ClanDialogProps = {
  guildId: string
  /** Absent : ajout d'un clan. */
  clan?: Pick<ClanView, 'id' | 'name' | 'tag'>
  /** `clan.statut` : choisir le statut à l'ajout. */
  canSetStatus: boolean
}

export const ClanDialog = ({ guildId, clan, canSetStatus }: ClanDialogProps) => {
  const [open, setOpen] = useState(false)
  const [name, setName] = useState(clan?.name ?? '')
  const [tag, setTag] = useState(clan?.tag ?? '')
  const [status, setStatus] = useState<ClanStatus>('neutre')
  const [error, setError] = useState<string | undefined>()
  const create = useCreateClan(guildId)
  const edit = useEditClan(guildId)
  const pending = create.isPending || edit.isPending

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const checked = checkClan({ name, tag })
    if (!checked.ok) {
      setError(checked.error)
      return
    }
    setError(undefined)
    const done = { onSuccess: () => setOpen(false) }
    if (clan) edit.mutate({ clanId: clan.id, body: checked.value }, done)
    else create.mutate({ ...checked.value, status }, done)
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        // À chaque ouverture, la fiche telle qu'elle est maintenant.
        if (next) {
          setName(clan?.name ?? '')
          setTag(clan?.tag ?? '')
          setStatus('neutre')
          setError(undefined)
        }
        setOpen(next)
      }}
    >
      <DialogTrigger asChild>
        {clan ? (
          <Button size="sm" variant="outline">
            <Pencil aria-hidden /> Modifier
          </Button>
        ) : (
          <Button size="sm">
            <Plus aria-hidden /> Ajouter un clan
          </Button>
        )}
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{clan ? 'Modifier le clan' : 'Ajouter un clan'}</DialogTitle>
          <DialogDescription>
            Le tag sert à retrouver le clan dans les alertes raid et les résultats d’ops : écrivez-le comme en jeu.
          </DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={submit} noValidate>
          <Field label="Nom" error={error}>
            {(props) => (
              <Input
                {...props}
                value={name}
                maxLength={NAME_MAX}
                autoComplete="off"
                onChange={(event) => setName(event.target.value)}
              />
            )}
          </Field>
          <Field label="Tag (facultatif)" hint="2 à 8 lettres ou chiffres, sans crochets.">
            {(props) => (
              <Input
                {...props}
                value={tag}
                maxLength={TAG_MAX + 2}
                autoComplete="off"
                placeholder="KRA"
                onChange={(event) => setTag(event.target.value)}
              />
            )}
          </Field>
          {!clan && canSetStatus && (
            <ToggleGroup
              type="single"
              value={status}
              onValueChange={(value) => {
                if (isStatus(value)) setStatus(value)
              }}
              aria-label="Statut"
            >
              {STATUS_ORDER.map((value) => (
                <ToggleGroupItem key={value} value={value}>
                  {STATUS_LABELS[value]}
                </ToggleGroupItem>
              ))}
            </ToggleGroup>
          )}
          <DialogFooter>
            <Button type="submit" disabled={pending}>
              {clan ? 'Enregistrer' : 'Ajouter'}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
