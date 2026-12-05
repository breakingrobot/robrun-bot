import type { OpView } from '@/api/types'
import { Button } from '@/atoms/Button'
import { opWhen } from '@/lib/guerre'

export type OpSwitcherProps = { ops: OpView[]; current: string; now: number; onPick: (opId: string) => void }

/** Autres ops ouvertes : un clic pour les suivre à l'écran. */
export const OpSwitcher = ({ ops, current, now, onPick }: OpSwitcherProps) => {
  const others = ops.filter((op) => op.id !== current)
  if (others.length === 0) return null
  return (
    <nav aria-label="Autres ops ouvertes" className="flex flex-wrap gap-2">
      {others.map((op) => (
        <Button key={op.id} type="button" size="sm" variant="outline" onClick={() => onPick(op.id)}>
          {op.label} · {opWhen(op.startsAt, now)}
        </Button>
      ))}
    </nav>
  )
}
