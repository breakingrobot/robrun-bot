// Déclarer ou corriger la base d'une équipe : titulaire de l'équipe, ou `raid.gerer` pour toute équipe.

import { useQuery } from '@tanstack/react-query'
import { MapPin, Pencil } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { districtsQuery, useSaveRaidBase } from '@/api/queries-raid'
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
import { checkSpot, COLONIES } from '@/lib/raid'
import type { SpotDraft } from '@/lib/raid'
import { DistrictFields } from '@/molecules/DistrictFields'
import { Field } from '@/molecules/Field'

export type BaseDialogProps = {
  guildId: string
  team: { id: string; name: string }
  /** Base déjà déclarée : le formulaire part de son emplacement. */
  base?: RaidBaseView | undefined
}

const draftOf = (base: RaidBaseView | undefined): SpotDraft => ({
  district: base?.district?.name ?? '',
  tier: '',
  colony: base ? String(base.colony) : '',
})

export const BaseDialog = ({ guildId, team, base }: BaseDialogProps) => {
  const [open, setOpen] = useState(false)
  const [draft, setDraft] = useState<SpotDraft>(() => draftOf(base))
  const [error, setError] = useState<string | null>(null)
  const mutation = useSaveRaidBase(guildId)
  // `null` tant que la liste n'est pas chargée : le niveau n'est alors pas exigé ici, le serveur tranche.
  const known = useQuery({ ...districtsQuery(guildId), enabled: open }).data?.districts ?? null

  const change = (next: boolean) => {
    setOpen(next)
    if (next) {
      setDraft(draftOf(base))
      setError(null)
    }
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const checked = checkSpot(draft, known)
    if (!checked.ok) {
      setError(checked.error)
      return
    }
    setError(null)
    mutation.mutate({ teamId: team.id, body: checked.value }, { onSuccess: () => setOpen(false) })
  }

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
          <DialogDescription>
            Emplacement sur la carte du cycle, tel qu’affiché en jeu (district et colonie) : il s’affiche dans chaque
            alerte.
          </DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={submit} noValidate>
          <div className="grid gap-4">
            <DistrictFields
              value={draft}
              known={known ?? []}
              onChange={(next) => setDraft((current) => ({ ...current, ...next }))}
            />
            <Field label="Colonie" hint={`1 à ${COLONIES}`}>
              {(props) => (
                <Input
                  {...props}
                  inputMode="numeric"
                  value={draft.colony}
                  onChange={(event) => setDraft((current) => ({ ...current, colony: event.target.value }))}
                />
              )}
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
