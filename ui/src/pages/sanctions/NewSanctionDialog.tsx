// Avertir ou noter un membre du clan : membre, nature, motif ; un avertissement prévient le membre en message
// privé sauf choix contraire, une note ne lui est jamais montrée.

import { Plus } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useCreateSanction } from '@/api/queries-sanctions'
import type { MemberRef, SanctionKind } from '@/api/types'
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
import { Label } from '@/atoms/Label'
import { Switch } from '@/atoms/Switch'
import { Textarea } from '@/atoms/Textarea'
import { ToggleGroup, ToggleGroupItem } from '@/atoms/ToggleGroup'
import { checkReason, KIND_LABELS, REASON_MAX } from '@/lib/sanctions'
import { CharCount } from '@/molecules/CharCount'
import { Field } from '@/molecules/Field'
import { MemberPicker } from '@/molecules/MemberPicker'

export type NewSanctionDialogProps = {
  guildId: string
  /** Membres du clan qu'on peut sanctionner. */
  candidates: MemberRef[]
  /** Membre déjà choisi (historique filtré). */
  initial?: MemberRef | undefined
}

const KINDS: readonly SanctionKind[] = ['avertissement', 'note']
const isKind = (value: string): value is SanctionKind => KINDS.some((kind) => kind === value)

export const NewSanctionDialog = ({ guildId, candidates, initial }: NewSanctionDialogProps) => {
  const [open, setOpen] = useState(false)
  const [target, setTarget] = useState<MemberRef | null>(initial ?? null)
  const [kind, setKind] = useState<SanctionKind>('avertissement')
  const [reason, setReason] = useState('')
  const [notify, setNotify] = useState(true)
  const [tried, setTried] = useState(false)
  const mutation = useCreateSanction(guildId)
  const reasonError = tried ? checkReason(reason, REASON_MAX) : null
  const targetError = tried && !target ? 'Choisissez un membre.' : null

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setTried(true)
    if (!target || checkReason(reason, REASON_MAX)) return
    mutation.mutate(
      { userId: target.id, kind, reason: reason.trim(), notify: kind === 'avertissement' && notify },
      {
        onSuccess: () => {
          setOpen(false)
          setReason('')
          setTried(false)
        },
      },
    )
  }

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>
        <Button size="sm">
          <Plus aria-hidden /> Nouvelle sanction
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Nouvelle sanction</DialogTitle>
          <DialogDescription>
            Consignée dans l’historique et le journal du staff. Aucune exclusion automatique.
          </DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={submit} noValidate>
          <Field label="Membre" error={targetError}>
            {(props) => (
              <MemberPicker
                {...props}
                members={candidates}
                value={target}
                onChange={setTarget}
                invalid={targetError !== null}
              />
            )}
          </Field>
          <ToggleGroup
            type="single"
            value={kind}
            onValueChange={(value) => {
              if (isKind(value)) setKind(value)
            }}
            aria-label="Nature"
          >
            {KINDS.map((value) => (
              <ToggleGroupItem key={value} value={value}>
                {KIND_LABELS[value]}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
          <Field
            label={kind === 'note' ? 'Ce qu’il faut retenir' : 'Motif, lu par le membre'}
            error={reasonError}
            hint={<CharCount value={reason} max={REASON_MAX} />}
          >
            {(props) => (
              <Textarea {...props} value={reason} rows={4} onChange={(event) => setReason(event.target.value)} />
            )}
          </Field>
          {kind === 'avertissement' ? (
            <div className="flex items-center gap-2">
              <Switch id="sanction-prevenir" checked={notify} onCheckedChange={setNotify} />
              <Label htmlFor="sanction-prevenir">Prévenir le membre en message privé</Label>
            </div>
          ) : (
            <p className="text-xs text-ink-subtle">Une note n’est jamais montrée au membre.</p>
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
