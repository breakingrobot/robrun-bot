// Correction d'un district par le staff (`raid.districts`) : nom et niveau. Le nom d'un autre district fusionne
// les deux (bases et cibles passent dans celui qui existait).

import { Pencil } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useCorrectDistrict } from '@/api/queries-raid'
import type { DistrictEntry } from '@/api/types'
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
import { DISTRICT_NAME_MAX, findDistrict, readDistrict, tierLabel, TIERS } from '@/lib/districts'
import { Field } from '@/molecules/Field'

export type DistrictDialogProps = {
  guildId: string
  district: DistrictEntry
  /** Référentiel, pour annoncer une fusion. */
  known: readonly DistrictEntry[]
}

export const DistrictDialog = ({ guildId, district, known }: DistrictDialogProps) => {
  const [open, setOpen] = useState(false)
  const [name, setName] = useState(district.name)
  const [tier, setTier] = useState(String(district.tier))
  const [error, setError] = useState<string | null>(null)
  const mutation = useCorrectDistrict(guildId)
  const others = known.filter((other) => other.id !== district.id)
  const twin = findDistrict(readDistrict(name).name, others)

  const change = (next: boolean) => {
    setOpen(next)
    if (next) {
      setName(district.name)
      setTier(String(district.tier))
      setError(null)
    }
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const typed = readDistrict(name).name
    if (typed === '' || [...typed].length > DISTRICT_NAME_MAX) {
      setError(`Indiquez le nom tel qu’il s’affiche en jeu (${DISTRICT_NAME_MAX} caractères au plus).`)
      return
    }
    setError(null)
    mutation.mutate(
      { districtId: district.id, body: { name: typed, tier: Number(tier) } },
      { onSuccess: () => setOpen(false) },
    )
  }

  return (
    <Dialog open={open} onOpenChange={change}>
      <DialogTrigger asChild>
        <Button size="sm" variant="ghost" aria-label={`Corriger ${district.label}`}>
          <Pencil aria-hidden /> Corriger
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Corriger {district.label}</DialogTitle>
          <DialogDescription>
            Bases et cibles suivent la correction. Le nom d’un autre district fusionne les deux.
          </DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={submit} noValidate>
          <Field
            label="Nom"
            hint={twin ? `Fusion avec ${twin.label} : ses bases et cibles s’y ajoutent.` : 'Tel qu’affiché en jeu.'}
          >
            {(props) => (
              <Input
                {...props}
                maxLength={DISTRICT_NAME_MAX}
                value={name}
                onChange={(event) => {
                  setName(event.target.value)
                  // Fusion : le district qui existait garde son niveau (modifiable ensuite).
                  const other = findDistrict(readDistrict(event.target.value).name, others)
                  if (other) setTier(String(other.tier))
                }}
              />
            )}
          </Field>
          <Field label="Niveau">
            {(props) => (
              <ToggleGroup
                {...props}
                type="single"
                aria-label="Niveau du district"
                value={tier}
                onValueChange={(next) => next && setTier(next)}
              >
                {TIERS.map((value) => (
                  <ToggleGroupItem key={value} value={String(value)}>
                    {tierLabel(value)}
                  </ToggleGroupItem>
                ))}
              </ToggleGroup>
            )}
          </Field>
          {error && (
            <p className="text-sm text-danger" role="alert">
              {error}
            </p>
          )}
          <DialogFooter>
            <Button type="submit" disabled={mutation.isPending}>
              {twin ? 'Fusionner' : 'Enregistrer'}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
