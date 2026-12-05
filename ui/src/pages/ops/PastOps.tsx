import type { OpView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { formatDateTime } from '@/lib/format'
import { OUTCOME_LABELS } from '@/lib/ops'
import { Section } from '@/molecules/Section'
import { OUTCOME_TONES } from '@/pages/ops/ops-tones'

export type PastOpsProps = { ops: OpView[] }

/** Dernières ops closes : résultat, précision, présents. */
export const PastOps = ({ ops }: PastOpsProps) =>
  ops.length === 0 ? null : (
    <Section id="passees" title="Ops passées" description="Les dix dernières ops closes.">
      <ul className="grid gap-2">
        {ops.map((op) => (
          <li
            key={op.id}
            className="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-xl border bg-card px-4 py-2.5 text-sm shadow-xs"
          >
            <span className="font-medium text-ink">{op.label}</span>
            <span className="text-ink-muted">{formatDateTime(op.startsAt)}</span>
            {op.outcome && <Badge variant={OUTCOME_TONES[op.outcome]}>{OUTCOME_LABELS[op.outcome]}</Badge>}
            <span className="text-ink-muted">
              {op.counts.present + op.counts.retard} venu{op.counts.present + op.counts.retard > 1 ? 's' : ''}
            </span>
            {op.resultNote && <span className="w-full text-ink-muted sm:w-auto">{op.resultNote}</span>}
          </li>
        ))}
      </ul>
    </Section>
  )
