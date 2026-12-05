// Ajouter, corriger ou supprimer une fiche (`encyclopedie.modifier`). Les champs proposés suivent la sorte ;
// tout ce qui n'est pas connu reste vide. La fiche corrigée est datée du jour.

import { Pencil, Plus, Trash2 } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useDeleteFiche, useSaveFiche } from '@/api/queries-encyclopedie'
import type { FicheKind, FicheView } from '@/api/types'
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
import { Textarea } from '@/atoms/Textarea'
import { ficheForm, kindLabel, readFicheForm } from '@/lib/encyclopedie'
import type { FicheForm, FicheFormErrors } from '@/lib/encyclopedie'
import { ConfirmAction } from '@/molecules/ConfirmAction'
import { Field } from '@/molecules/Field'

export type FicheDialogProps = {
  guildId: string
  kind: FicheKind
  /** Fiche à corriger ; absente : nouvelle fiche. */
  fiche?: FicheView | undefined
}

const PRICE_LABEL: Partial<Record<FicheKind, string>> = {
  objet: 'Prix de revente (notoriété 1, $)',
  braquage: 'Butin ($)',
}

export const FicheDialog = ({ guildId, kind, fiche }: FicheDialogProps) => {
  const [open, setOpen] = useState(false)
  const [form, setForm] = useState<FicheForm>(() => ficheForm(kind, fiche))
  const [errors, setErrors] = useState<FicheFormErrors>({})
  const save = useSaveFiche(guildId)
  const remove = useDeleteFiche(guildId)

  const change = (next: boolean) => {
    setOpen(next)
    if (next) {
      setForm(ficheForm(kind, fiche))
      setErrors({})
    }
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const read = readFicheForm(form)
    if (!read.ok) {
      setErrors(read.errors)
      return
    }
    setErrors({})
    save.mutate({ ficheId: fiche?.id ?? null, body: read.input }, { onSuccess: () => setOpen(false) })
  }

  const set = (key: keyof FicheForm) => (event: { target: { value: string } }) =>
    setForm((current) => ({ ...current, [key]: event.target.value }))
  const label = kindLabel(kind)

  return (
    <Dialog open={open} onOpenChange={change}>
      <DialogTrigger asChild>
        {fiche ? (
          <Button size="sm" variant="ghost" aria-label={`Corriger ${fiche.name}`}>
            <Pencil aria-hidden /> Corriger
          </Button>
        ) : (
          <Button size="sm" variant="outline">
            <Plus aria-hidden /> Ajouter
          </Button>
        )}
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{fiche ? `Corriger « ${fiche.name} »` : `Nouvelle fiche : ${label.toLowerCase()}`}</DialogTitle>
          <DialogDescription>
            Laissez vide ce que vous ne savez pas : mieux vaut une case vide qu’un chiffre faux.
          </DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={submit} noValidate>
          <Field label="Nom" error={errors.name}>
            {(props) => <Input {...props} maxLength={60} value={form.name} onChange={set('name')} />}
          </Field>
          {PRICE_LABEL[kind] && (
            <Field label={PRICE_LABEL[kind]} error={errors.price}>
              {(props) => <Input {...props} inputMode="numeric" value={form.price} onChange={set('price')} />}
            </Field>
          )}
          {kind === 'braquage' && (
            <>
              <Field label="Temps pour tout ouvrir" hint="6:18 ou 378 (secondes)" error={errors.duration}>
                {(props) => <Input {...props} value={form.duration} onChange={set('duration')} />}
              </Field>
              <Field label="Matériel" hint="Un objet par ligne">
                {(props) => <Textarea {...props} value={form.material} onChange={set('material')} />}
              </Field>
            </>
          )}
          {kind === 'troc' && (
            <Field label="Lenny demande">
              {(props) => <Input {...props} maxLength={100} value={form.gives} onChange={set('gives')} />}
            </Field>
          )}
          {kind === 'carte' && (
            <Field label="Lien" hint="https://…" error={errors.url}>
              {(props) => <Input {...props} type="url" maxLength={300} value={form.url} onChange={set('url')} />}
            </Field>
          )}
          <Field label="Notes">
            {(props) => <Textarea {...props} maxLength={300} value={form.notes} onChange={set('notes')} />}
          </Field>
          <Field label="Source" hint="Patch, relevé en jeu…">
            {(props) => <Input {...props} maxLength={120} value={form.source} onChange={set('source')} />}
          </Field>
          <DialogFooter className="gap-2">
            {fiche && (
              <ConfirmAction
                trigger={
                  <Button type="button" variant="ghost" className="text-danger">
                    <Trash2 aria-hidden /> Supprimer
                  </Button>
                }
                title={`Supprimer « ${fiche.name} » ?`}
                description="La fiche disparaît pour tout le clan, sur le site comme sur Discord."
                confirm="Supprimer"
                pending={remove.isPending}
                onConfirm={() => remove.mutate(fiche, { onSuccess: () => setOpen(false) })}
              />
            )}
            <Button type="submit" disabled={save.isPending}>
              Enregistrer
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
