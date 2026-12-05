import { Check, Clock, X } from 'lucide-react'
import type { LucideIcon } from 'lucide-react'

import { useAnswerOp } from '@/api/queries-ops'
import type { OpStatus, OpView } from '@/api/types'
import { Button } from '@/atoms/Button'
import { STATUS_LABELS, STATUS_ORDER } from '@/lib/ops'

const ICONS: Record<OpStatus, LucideIcon> = { present: Check, retard: Clock, absent: X }

export type AnswerButtonsProps = { guildId: string; op: Pick<OpView, 'id' | 'label' | 'mine'> }

/** Présent, Retard ou Absent : la réponse en cours est enfoncée. */
export const AnswerButtons = ({ guildId, op }: AnswerButtonsProps) => {
  const mutation = useAnswerOp(guildId)
  return (
    <div className="flex flex-wrap gap-2" role="group" aria-label={`Votre réponse à ${op.label}`}>
      {STATUS_ORDER.map((status) => {
        const Icon = ICONS[status]
        const active = op.mine === status
        return (
          <Button
            key={status}
            size="sm"
            variant={active ? 'default' : 'outline'}
            aria-pressed={active}
            disabled={mutation.isPending}
            onClick={() => {
              if (!active) mutation.mutate({ opId: op.id, status })
            }}
          >
            <Icon aria-hidden /> {STATUS_LABELS[status]}
          </Button>
        )
      })}
    </div>
  )
}
