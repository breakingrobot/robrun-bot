// Refuser une proposition, avec un motif facultatif montré à son auteur (`bonplan.valider`).

import { X } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useReviewBonPlan } from '@/api/queries-bonsplans'
import type { BonPlanView } from '@/api/types'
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
import { Textarea } from '@/atoms/Textarea'
import { REASON_MAX } from '@/lib/bonsplans'
import { Field } from '@/molecules/Field'

export type RefuseDialogProps = {
  guildId: string
  plan: BonPlanView
}

export const RefuseDialog = ({ guildId, plan }: RefuseDialogProps) => {
  const [open, setOpen] = useState(false)
  const [reason, setReason] = useState('')
  const mutation = useReviewBonPlan(guildId)

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const body = { verdict: 'refuser' as const, reason: reason.trim() === '' ? null : reason.trim() }
    mutation.mutate({ planId: plan.id, body }, { onSuccess: () => setOpen(false) })
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setOpen(next)
        if (next) setReason('')
      }}
    >
      <DialogTrigger asChild>
        <Button size="sm" variant="outline">
          <X aria-hidden /> Refuser
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Refuser « {plan.title} »</DialogTitle>
          <DialogDescription>L’auteur voit le refus et son motif dans ses propositions.</DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={submit}>
          <Field label="Motif" hint={`Facultatif, ${REASON_MAX} caractères au plus`}>
            {(props) => (
              <Textarea
                {...props}
                maxLength={REASON_MAX}
                value={reason}
                onChange={(event) => setReason(event.target.value)}
              />
            )}
          </Field>
          <DialogFooter>
            <Button type="submit" variant="destructive" disabled={mutation.isPending}>
              Refuser
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
