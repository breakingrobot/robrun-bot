import { ExternalLink, Volume2 } from 'lucide-react'

import type { OpView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { formatDateTime, formatRelative, formatTime } from '@/lib/format'
import { OUTCOME_LABELS, phaseLabel, sizeLabel, STATUS_LABELS, STATUS_ORDER } from '@/lib/ops'
import { cn } from '@/lib/utils'
import { AnswerButtons } from '@/pages/ops/AnswerButtons'
import { CompositionBlock } from '@/pages/ops/CompositionBlock'
import { OUTCOME_TONES, STATUS_TONES } from '@/pages/ops/ops-tones'
import { OpStaffActions } from '@/pages/ops/OpStaffActions'

export type OpCardProps = {
  guildId: string
  op: OpView
  /** Membre du clan avec `op.repondre`. */
  canAnswer: boolean
  /** `op.creer`. */
  canManage: boolean
  now: number
}

/** Une op : horaire et phases, réponses, composition par trios, actions. */
export const OpCard = ({ guildId, op, canAnswer, canManage, now }: OpCardProps) => {
  const conflict = op.phases.length > 0
  const open = op.closedAt === null
  return (
    <article className="grid gap-3 rounded-xl border bg-card px-4 py-3 shadow-xs" aria-label={op.label}>
      <header className="flex flex-wrap items-start gap-2">
        <div className="min-w-0 flex-1">
          <h3 className="font-semibold text-ink">{op.label}</h3>
          <p className="text-sm text-ink-muted">
            {conflict ? 'Combat ' : ''}
            {formatDateTime(op.startsAt)} · {formatRelative(op.startsAt, now)}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-1">
          {op.currentPhase && <Badge variant="brand">{phaseLabel(op.kind, op.currentPhase)} en cours</Badge>}
          {op.outcome && <Badge variant={OUTCOME_TONES[op.outcome]}>{OUTCOME_LABELS[op.outcome]}</Badge>}
          <Badge variant="outline">{sizeLabel(conflict, op.size)}</Badge>
          {op.server && <Badge variant="neutral">{op.server}</Badge>}
        </div>
      </header>

      {conflict && (
        <ol className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-ink-muted" aria-label="Phases">
          {op.phases.map((phase) => (
            <li key={phase.phase} className={cn(op.currentPhase === phase.phase && 'font-semibold text-brand')}>
              {phaseLabel(op.kind, phase.phase)} {formatTime(phase.startsAt)}–{formatTime(phase.endsAt)}
            </li>
          ))}
        </ol>
      )}

      <div className="flex flex-wrap items-center gap-2 text-sm">
        {STATUS_ORDER.map((status) => (
          <Badge key={status} variant={STATUS_TONES[status]}>
            {STATUS_LABELS[status]} · {op.counts[status]}
          </Badge>
        ))}
        {op.voiceChannelId && (
          <span className="inline-flex items-center gap-1 text-xs text-ink-muted">
            <Volume2 aria-hidden className="size-3.5" /> Vocal d’op ouvert
          </span>
        )}
        {op.messageUrl && (
          <a
            href={op.messageUrl}
            target="_blank"
            rel="noreferrer"
            className="tap ml-auto inline-flex items-center gap-1 text-xs text-brand hover:underline"
          >
            Message sur Discord <ExternalLink aria-hidden className="size-3" />
          </a>
        )}
      </div>

      {open && canAnswer && <AnswerButtons guildId={guildId} op={op} />}

      {op.responses.length > 0 && (
        <details className="text-sm">
          <summary className="tap cursor-pointer text-ink-muted">Réponses ({op.responses.length})</summary>
          <ul className="mt-2 grid gap-1 sm:grid-cols-2">
            {op.responses.map((response) => (
              <li key={response.member.id} className="flex items-center justify-between gap-2">
                <span className="min-w-0 truncate">{response.member.name}</span>
                <span className="flex items-center gap-1">
                  {response.fromAbsence && <span className="text-xs text-ink-subtle">absence déclarée</span>}
                  <Badge variant={STATUS_TONES[response.status]}>{STATUS_LABELS[response.status]}</Badge>
                </span>
              </li>
            ))}
          </ul>
        </details>
      )}

      {op.composition && <CompositionBlock composition={op.composition} />}

      {op.resultNote && <p className="text-sm text-ink-muted">{op.resultNote}</p>}

      <footer className="flex flex-wrap items-center justify-between gap-2 text-xs text-ink-subtle">
        <span>Créée par {op.createdBy.name}</span>
        {open && canManage && <OpStaffActions guildId={guildId} op={op} />}
      </footer>
    </article>
  )
}
