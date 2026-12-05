// Clore une op (résultat, précision) ou l'annuler : `op.creer`, journalisé par le bot.

import { Ban, Flag } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useCloseOp } from '@/api/queries-ops'
import type { OpView } from '@/api/types'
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
import { ToggleGroup, ToggleGroupItem } from '@/atoms/ToggleGroup'
import { OUTCOME_LABELS } from '@/lib/ops'
import { CharCount } from '@/molecules/CharCount'
import { ConfirmAction } from '@/molecules/ConfirmAction'
import { Field } from '@/molecules/Field'

const NOTE_MAX = 200

export type OpStaffActionsProps = { guildId: string; op: Pick<OpView, 'id' | 'label'> }

export const OpStaffActions = ({ guildId, op }: OpStaffActionsProps) => {
  const [open, setOpen] = useState(false)
  const [outcome, setOutcome] = useState<'reussie' | 'echouee'>('reussie')
  const [note, setNote] = useState('')
  const mutation = useCloseOp(guildId)

  const submit = (event: FormEvent) => {
    event.preventDefault()
    mutation.mutate({ opId: op.id, body: { outcome, note: note.trim() || null } }, { onSuccess: () => setOpen(false) })
  }

  return (
    <div className="flex flex-wrap gap-2">
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogTrigger asChild>
          <Button size="sm" variant="outline">
            <Flag aria-hidden /> Clore
          </Button>
        </DialogTrigger>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Clore l’op</DialogTitle>
            <DialogDescription>
              {op.label} : le résultat compte dans l’assiduité, le vocal d’op disparaît.
            </DialogDescription>
          </DialogHeader>
          <form className="grid gap-4" onSubmit={submit}>
            <ToggleGroup
              type="single"
              value={outcome}
              onValueChange={(value) => {
                if (value === 'reussie' || value === 'echouee') setOutcome(value)
              }}
              aria-label="Résultat"
            >
              <ToggleGroupItem value="reussie">{OUTCOME_LABELS.reussie}</ToggleGroupItem>
              <ToggleGroupItem value="echouee">{OUTCOME_LABELS.echouee}</ToggleGroupItem>
            </ToggleGroup>
            <Field label="Précision (facultatif)" hint={<CharCount value={note} max={NOTE_MAX} />}>
              {(props) => (
                <Textarea
                  {...props}
                  value={note}
                  maxLength={NOTE_MAX}
                  placeholder="Butin, adversaire…"
                  onChange={(event) => setNote(event.target.value)}
                />
              )}
            </Field>
            <DialogFooter>
              <Button type="submit" disabled={mutation.isPending}>
                Clore l’op
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>
      <ConfirmAction
        trigger={
          <Button size="sm" variant="ghost">
            <Ban aria-hidden /> Annuler l’op
          </Button>
        }
        title="Annuler cette op ?"
        description="Ses réponses restent, son vocal disparaît ; elle ne compte pas dans l’assiduité."
        confirm="Oui, annuler l’op"
        pending={mutation.isPending}
        onConfirm={() => mutation.mutate({ opId: op.id, body: { outcome: 'annulee' } })}
      />
    </div>
  )
}
