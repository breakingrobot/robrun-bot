// Actions des Leads sur un cycle en cours : corriger le wipe, clore le cycle.

import { Flag, TimerReset } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useCloseCycle, useSetWipe } from '@/api/queries-clan'
import type { CycleSummary } from '@/api/types'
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
import { cycleTitle, fromLocalInput, toLocalInput } from '@/lib/clan'
import { ConfirmAction } from '@/molecules/ConfirmAction'
import { Field } from '@/molecules/Field'

export type CycleStaffActionsProps = { guildId: string; cycle: CycleSummary }

export const CycleStaffActions = ({ guildId, cycle }: CycleStaffActionsProps) => {
  const [open, setOpen] = useState(false)
  const [wipeAt, setWipeAt] = useState(() => toLocalInput(cycle.wipeAt))
  const [error, setError] = useState<string | null>(null)
  const setWipe = useSetWipe(guildId)
  const close = useCloseCycle(guildId)

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const iso = fromLocalInput(wipeAt)
    if (!iso) {
      setError('Date et heure du wipe.')
      return
    }
    setWipe.mutate({ cycleId: cycle.id, wipeAt: iso }, { onSuccess: () => setOpen(false) })
  }

  return (
    <>
      <Dialog
        open={open}
        onOpenChange={(next) => {
          setOpen(next)
          setWipeAt(toLocalInput(cycle.wipeAt))
          setError(null)
        }}
      >
        <DialogTrigger asChild>
          <Button size="sm" variant="outline">
            <TimerReset aria-hidden /> Corriger le wipe
          </Button>
        </DialogTrigger>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Corriger le wipe · {cycleTitle(cycle)}</DialogTitle>
            <DialogDescription>
              L’heure saisie prime sur le calcul et sur l’estimation. Les rappels et le panneau suivent.
            </DialogDescription>
          </DialogHeader>
          <form className="grid gap-4" onSubmit={submit} noValidate>
            <Field label="Wipe" error={error}>
              {(props) => (
                <Input
                  {...props}
                  type="datetime-local"
                  value={wipeAt}
                  onChange={(event) => setWipeAt(event.target.value)}
                />
              )}
            </Field>
            <DialogFooter>
              <Button type="submit" disabled={setWipe.isPending}>
                Enregistrer
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>
      <ConfirmAction
        trigger={
          <Button size="sm" variant="ghost">
            <Flag aria-hidden /> Clore
          </Button>
        }
        title={`Clore le cycle ${cycleTitle(cycle)} ?`}
        description="Le cycle passe à l’archive et ses équipes sont figées. Si c’est le dernier cycle ouvert, le vote du prochain serveur repart de zéro."
        confirm="Clore le cycle"
        pending={close.isPending}
        onConfirm={() => close.mutate(cycle.id)}
      />
    </>
  )
}
