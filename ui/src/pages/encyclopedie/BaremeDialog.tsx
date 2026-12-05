// Corriger le barème des calculateurs (`encyclopedie.modifier`) : multiplicateurs de notoriété, blanchiment,
// décodeurs et fusibles. Le serveur vérifie les bornes ; le barème corrigé est daté du jour.

import { SlidersHorizontal } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useSaveBareme } from '@/api/queries-encyclopedie'
import type { BaremeView } from '@/api/types'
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
import { Field } from '@/molecules/Field'

type Draft = Record<'stolen' | 'cargo' | 'laundering' | 'decoders' | 'fuses' | 'seconds', string>

const draftOf = (bareme: BaremeView): Draft => ({
  stolen: bareme.stolenPercent.join(', '),
  cargo: bareme.cargoPercent.join(', '),
  laundering: String(bareme.launderingPerHour),
  decoders: bareme.decoders.join(', '),
  fuses: bareme.fuses.join(', '),
  seconds: String(bareme.decoderSeconds),
})

/** « 100, 110, 120 » → nombres ; `null` si la liste n'a pas `length` entiers. */
export const readList = (text: string, length: number): number[] | null => {
  const parts = text.split(/[,;\s]+/u).filter(Boolean)
  if (parts.length !== length || !parts.every((part) => /^\d+$/u.test(part))) return null
  return parts.map((part) => Math.trunc(Number(part)))
}

export const BaremeDialog = ({ guildId, bareme }: { guildId: string; bareme: BaremeView }) => {
  const [open, setOpen] = useState(false)
  const [draft, setDraft] = useState<Draft>(() => draftOf(bareme))
  const [error, setError] = useState<string | null>(null)
  const mutation = useSaveBareme(guildId)

  const change = (next: boolean) => {
    setOpen(next)
    if (next) {
      setDraft(draftOf(bareme))
      setError(null)
    }
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const stolenPercent = readList(draft.stolen, 5)
    const cargoPercent = readList(draft.cargo, 5)
    const decoders = readList(draft.decoders, 3)
    const fuses = readList(draft.fuses, 3)
    const launderingPerHour = Number(draft.laundering.replaceAll(/\s/gu, ''))
    const decoderSeconds = Number(draft.seconds)
    if (!stolenPercent || !cargoPercent || !decoders || !fuses) {
      setError('Cinq valeurs par multiplicateur (niveaux 1 à 5), trois pour décodeurs et fusibles (I, II, III).')
      return
    }
    if (!Number.isInteger(launderingPerHour) || !Number.isInteger(decoderSeconds)) {
      setError('Blanchiment et temps de pose : nombres entiers.')
      return
    }
    setError(null)
    mutation.mutate(
      { stolenPercent, cargoPercent, launderingPerHour, decoders, fuses, decoderSeconds },
      { onSuccess: () => setOpen(false) },
    )
  }

  const set = (key: keyof Draft) => (event: { target: { value: string } }) =>
    setDraft((current) => ({ ...current, [key]: event.target.value }))

  return (
    <Dialog open={open} onOpenChange={change}>
      <DialogTrigger asChild>
        <Button size="sm" variant="outline">
          <SlidersHorizontal aria-hidden /> Corriger le barème
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Barème des calculateurs</DialogTitle>
          <DialogDescription>
            Valeurs relevées par la communauté : corrigez-les quand un patch les change.
          </DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={submit} noValidate>
          <Field label="Revente des objets volés (%)" hint="Notoriété 1 à 5, ex. 100, 110, 120, 135, 150">
            {(props) => <Input {...props} value={draft.stolen} onChange={set('stolen')} />}
          </Field>
          <Field label="Revente du cargo (%)" hint="Notoriété 1 à 5">
            {(props) => <Input {...props} value={draft.cargo} onChange={set('cargo')} />}
          </Field>
          <Field label="Blanchiment par heure ($)">
            {(props) => <Input {...props} inputMode="numeric" value={draft.laundering} onChange={set('laundering')} />}
          </Field>
          <div className="grid gap-4 sm:grid-cols-3">
            <Field label="Décodeurs I, II, III">
              {(props) => <Input {...props} value={draft.decoders} onChange={set('decoders')} />}
            </Field>
            <Field label="Fusibles I, II, III">
              {(props) => <Input {...props} value={draft.fuses} onChange={set('fuses')} />}
            </Field>
            <Field label="Pose (secondes)">
              {(props) => <Input {...props} inputMode="numeric" value={draft.seconds} onChange={set('seconds')} />}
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
