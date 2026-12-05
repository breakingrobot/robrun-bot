// Lever une sanction : motif facultatif ; la sanction reste dans l'historique, marquée levée.

import { Undo2 } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useLiftSanction } from '@/api/queries-sanctions'
import type { SanctionView } from '@/api/types'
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
import { checkReason, KIND_LABELS, LIFT_REASON_MAX } from '@/lib/sanctions'
import { CharCount } from '@/molecules/CharCount'
import { Field } from '@/molecules/Field'

export type LiftSanctionDialogProps = { guildId: string; sanction: Pick<SanctionView, 'id' | 'kind' | 'member'> }

export const LiftSanctionDialog = ({ guildId, sanction }: LiftSanctionDialogProps) => {
  const [open, setOpen] = useState(false)
  const [reason, setReason] = useState('')
  const mutation = useLiftSanction(guildId)
  const error = reason.trim() ? checkReason(reason, LIFT_REASON_MAX) : null

  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (error) return
    mutation.mutate(
      { sanctionId: sanction.id, body: { reason: reason.trim() || null } },
      { onSuccess: () => setOpen(false) },
    )
  }

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>
        <Button size="sm" variant="outline">
          <Undo2 aria-hidden /> Lever
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Lever la sanction</DialogTitle>
          <DialogDescription>
            {KIND_LABELS[sanction.kind]} de {sanction.member.name} : elle reste dans l’historique, marquée levée.
          </DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={submit}>
          <Field label="Pourquoi (facultatif)" error={error} hint={<CharCount value={reason} max={LIFT_REASON_MAX} />}>
            {(props) => (
              <Textarea {...props} value={reason} rows={3} onChange={(event) => setReason(event.target.value)} />
            )}
          </Field>
          <DialogFooter>
            <Button type="submit" disabled={mutation.isPending || error !== null}>
              Lever la sanction
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
