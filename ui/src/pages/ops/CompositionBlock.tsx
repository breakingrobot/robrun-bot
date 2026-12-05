import type { Composition, MemberRef, OpStatus } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { STATUS_LABELS } from '@/lib/ops'
import { cn } from '@/lib/utils'
import { STATUS_TONES } from '@/pages/ops/ops-tones'

const names = (members: MemberRef[]) => members.map((member) => member.name).join(', ')

const Titulaire = ({ name, status }: { name: string; status: OpStatus | null }) => (
  <li className="flex items-center justify-between gap-2 text-sm">
    <span className="min-w-0 truncate">{name}</span>
    {status ? (
      <Badge variant={STATUS_TONES[status]}>{STATUS_LABELS[status]}</Badge>
    ) : (
      <span className="text-xs text-ink-subtle">Pas répondu</span>
    )}
  </li>
)

export type CompositionBlockProps = { composition: Composition }

/** Trios des équipes du cycle : qui vient, places libres, remplaçants proposés. */
export const CompositionBlock = ({ composition }: CompositionBlockProps) => (
  <div className="grid gap-2">
    <p className="text-xs font-medium tracking-wide text-ink-subtle uppercase">
      Trios complets · {composition.completeTrios}
      {composition.neededTrios === null ? '' : `/${composition.neededTrios}`}
    </p>
    {composition.teams.length === 0 ? (
      <p className="text-sm text-ink-muted">Aucune équipe dans le cycle en cours.</p>
    ) : (
      <ul className="grid gap-2 sm:grid-cols-2">
        {composition.teams.map((team) => (
          <li
            key={team.teamId}
            className={cn('rounded-lg border px-3 py-2', team.absent && 'opacity-60')}
            aria-label={`Trio ${team.name}`}
          >
            <div className="flex items-center justify-between gap-2">
              <span className="truncate font-medium text-ink">{team.name}</span>
              {team.absent ? (
                <Badge variant="neutral">Absente</Badge>
              ) : team.missing === 0 ? (
                <Badge variant="success">Complet</Badge>
              ) : (
                <Badge variant="warning">
                  {team.missing} place{team.missing > 1 ? 's' : ''}
                </Badge>
              )}
            </div>
            <ul className="mt-1.5 grid gap-1">
              {team.titulaires.map((item) => (
                <Titulaire key={item.member.id} name={item.member.name} status={item.status} />
              ))}
            </ul>
            {team.fill.length > 0 && (
              <p className="mt-1 text-xs text-ink-muted">Remplaçants qui viennent : {names(team.fill)}</p>
            )}
            {team.suggested.length > 0 && <p className="mt-1 text-xs text-brand">Proposés : {names(team.suggested)}</p>}
          </li>
        ))}
      </ul>
    )}
    {composition.free.length > 0 && (
      <p className="text-sm text-ink-muted">Viennent aussi, sans place dans un trio : {names(composition.free)}</p>
    )}
  </div>
)
