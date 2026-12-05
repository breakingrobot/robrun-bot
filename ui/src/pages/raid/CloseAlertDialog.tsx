// Clore une alerte : issue et clan attaquant. Qui l'a lancée, un défenseur (« J'arrive ») ou `raid.gerer`.

import { Flag } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useCloseRaidAlert } from '@/api/queries-raid'
import type { RaidAlertView, RaidOutcome } from '@/api/types'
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
import { ATTACKER_MAX, OUTCOME_LABELS, OUTCOME_ORDER } from '@/lib/raid'
import { Field } from '@/molecules/Field'

export type CloseAlertDialogProps = { guildId: string; alert: Pick<RaidAlertView, 'id' | 'teamName'> }

const isOutcome = (value: string): value is RaidOutcome => OUTCOME_ORDER.some((outcome) => outcome === value)

export const CloseAlertDialog = ({ guildId, alert }: CloseAlertDialogProps) => {
  const [open, setOpen] = useState(false)
  const [outcome, setOutcome] = useState<RaidOutcome>('repousse')
  const [attacker, setAttacker] = useState('')
  const mutation = useCloseRaidAlert(guildId)

  const submit = (event: FormEvent) => {
    event.preventDefault()
    mutation.mutate(
      { alertId: alert.id, body: { outcome, attacker: attacker.trim() || null } },
      { onSuccess: () => setOpen(false) },
    )
  }

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>
        <Button size="sm" variant="outline">
          <Flag aria-hidden /> Clore
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Clore l’alerte</DialogTitle>
          <DialogDescription>
            Raid sur la base « {alert.teamName} » : l’issue reste dans l’historique, le vocal de défense disparaît.
          </DialogDescription>
        </DialogHeader>
        <form className="grid gap-4" onSubmit={submit}>
          <ToggleGroup
            type="single"
            value={outcome}
            onValueChange={(value) => {
              if (isOutcome(value)) setOutcome(value)
            }}
            aria-label="Issue"
          >
            {OUTCOME_ORDER.map((value) => (
              <ToggleGroupItem key={value} value={value}>
                {OUTCOME_LABELS[value]}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
          <Field label="Clan attaquant (facultatif)">
            {(props) => (
              <Input
                {...props}
                value={attacker}
                maxLength={ATTACKER_MAX}
                placeholder="Tag ou nom"
                onChange={(event) => setAttacker(event.target.value)}
              />
            )}
          </Field>
          <DialogFooter>
            <Button type="submit" disabled={mutation.isPending}>
              Clore l’alerte
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
