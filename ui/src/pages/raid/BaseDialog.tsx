// Déclarer ou corriger la base d'une équipe : titulaire de l'équipe, ou `raid.gerer` pour toute équipe.

import { MapPin, Pencil } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useSaveRaidBase } from '@/api/queries-raid'
import type { RaidBaseView } from '@/api/types'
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
import { checkSpot, COLONIES, DISTRICTS, PLOT_MAX } from '@/lib/raid'
import type { SpotDraft } from '@/lib/raid'
import { Field } from '@/molecules/Field'

export type BaseDialogProps = {
  guildId: string
  team: { id: string; name: string }
  /** Base déjà déclarée : le formulaire part de son emplacement. */
  base?: RaidBaseView | undefined
}

const draftOf = (base: RaidBaseView | undefined): SpotDraft =>
  base
    ? { district: String(base.district), colony: String(base.colony), plot: base.plot }
    : { district: '', colony: '', plot: '' }

export const BaseDialog = ({ guildId, team, base }: BaseDialogProps) => {
  const [open, setOpen] = useState(false)
  const [draft, setDraft] = useState<SpotDraft>(() => draftOf(base))
  const [error, setError] = useState<string | null>(null)
  const mutation = useSaveRaidBase(guildId)

  const change = (next: boolean) => {
    setOpen(next)
    if (next) {
      setDraft(draftOf(base))
      setError(null)
    }
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const checked = checkSpot(draft)
    if (!checked.ok) {
      setError(checked.error)
      return
    }
    setError(null)
    mutation.mutate({ teamId: team.id, body: checked.value }, { onSuccess: () => setOpen(false) })
  }

  const set = (key: keyof SpotDraft) => (event: { target: { value: string } }) =>
    setDraft((current) => ({ ...current, [key]: event.target.value }))

  return (
    <Dialog open={open} onOpenChange={change}>
      <DialogTrigger asChild>
        {base ? (
          <Button size="sm" variant="ghost">
            <Pencil aria-hidden /> Modifier
          </Button>
        ) : (
          <Button size="sm" variant="outline">
            <MapPin aria-hidden /> Déclarer la base de {team.name}
          </Button>
        )}
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Base de {team.name}</DialogTitle>
          <DialogDescription>Emplacement sur la carte du cycle : il s’affiche dans chaque alerte.</DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={submit} noValidate>
          <div className="grid gap-4 sm:grid-cols-3">
            <Field label="District" hint={`1 à ${DISTRICTS}`}>
              {(props) => <Input {...props} inputMode="numeric" value={draft.district} onChange={set('district')} />}
            </Field>
            <Field label="Colonie" hint={`1 à ${COLONIES}`}>
              {(props) => <Input {...props} inputMode="numeric" value={draft.colony} onChange={set('colony')} />}
            </Field>
            <Field label="Terrain" hint="Tel que vous le notez">
              {(props) => <Input {...props} maxLength={PLOT_MAX} value={draft.plot} onChange={set('plot')} />}
            </Field>
          </div>
          {error && (
            <p className="text-sm text-danger" role="alert">
              {error}
            </p>
          )}
          <DialogFooter>
            <Button type="submit" disabled={mutation.isPending}>
              Enregistrer
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
