// Proposer un bon plan : il attend la relecture du staff avant d'être visible du clan.

import { PenLine } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useProposeBonPlan } from '@/api/queries-bonsplans'
import type { BonPlanCategory, BonPlanCategoryInfo } from '@/api/types'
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
import { ToggleGroup, ToggleGroupItem } from '@/atoms/ToggleGroup'
import { BODY_MAX, checkDraft, LINK_MAX, TITLE_MAX } from '@/lib/bonsplans'
import type { PlanDraft } from '@/lib/bonsplans'
import { Field } from '@/molecules/Field'

export type ProposeDialogProps = {
  guildId: string
  categories: BonPlanCategoryInfo[]
}

const EMPTY: PlanDraft = { title: '', body: '', category: null, link: '' }

export const ProposeDialog = ({ guildId, categories }: ProposeDialogProps) => {
  const [open, setOpen] = useState(false)
  const [draft, setDraft] = useState<PlanDraft>(EMPTY)
  const [error, setError] = useState<string | null>(null)
  const mutation = useProposeBonPlan(guildId)

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const checked = checkDraft(draft)
    if (!checked.ok) {
      setError(checked.error)
      return
    }
    setError(null)
    mutation.mutate(checked.value, { onSuccess: () => setOpen(false) })
  }

  const set = (key: 'title' | 'body' | 'link') => (event: { target: { value: string } }) =>
    setDraft((current) => ({ ...current, [key]: event.target.value }))

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setOpen(next)
        if (next) {
          setDraft(EMPTY)
          setError(null)
        }
      }}
    >
      <DialogTrigger asChild>
        <Button>
          <PenLine aria-hidden /> Proposer un bon plan
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Proposer un bon plan</DialogTitle>
          <DialogDescription>Le staff le relit avant de le montrer au clan.</DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={submit} noValidate>
          <Field label="Titre">
            {(props) => <Input {...props} maxLength={TITLE_MAX} value={draft.title} onChange={set('title')} />}
          </Field>
          <div className="grid gap-1.5">
            <span className="text-sm font-medium text-ink-muted" id="categorie-bon-plan">
              Catégorie
            </span>
            <ToggleGroup
              type="single"
              className="flex flex-wrap"
              aria-labelledby="categorie-bon-plan"
              value={draft.category ?? ''}
              onValueChange={(value) =>
                setDraft((current) => ({ ...current, category: value === '' ? null : (value as BonPlanCategory) }))
              }
            >
              {categories.map((category) => (
                <ToggleGroupItem key={category.code} value={category.code}>
                  <span aria-hidden>{category.emoji}</span> {category.label}
                </ToggleGroupItem>
              ))}
            </ToggleGroup>
          </div>
          <Field label="Le bon plan" hint="Expliquez-le pour qu’un nouveau le comprenne.">
            {(props) => <Textarea {...props} rows={5} maxLength={BODY_MAX} value={draft.body} onChange={set('body')} />}
          </Field>
          <Field label="Lien" hint="Facultatif : https vers une capture ou une source.">
            {(props) => (
              <Input {...props} inputMode="url" maxLength={LINK_MAX} value={draft.link} onChange={set('link')} />
            )}
          </Field>
          {error && (
            <p className="text-sm text-danger" role="alert">
              {error}
            </p>
          )}
          <DialogFooter>
            <Button type="submit" disabled={mutation.isPending}>
              Envoyer
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
