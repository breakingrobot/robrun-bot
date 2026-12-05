// Liste de minuteurs (les miens, ou ceux du clan) : temps restant, avancement, arrêter et relancer pour les siens.

import { RotateCcw, Square, Timer } from 'lucide-react'

import { useRelaunchTimer, useStopTimer } from '@/api/queries-minuteurs'
import type { TimerView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { Button } from '@/atoms/Button'
import { formatTime } from '@/lib/format'
import { durationLabel, KIND_EMOJI, progress, remainingSeconds } from '@/lib/minuteurs'
import { EmptyState } from '@/molecules/EmptyState'
import { MemberName } from '@/molecules/MemberName'
import { Section } from '@/molecules/Section'

export type TimerListProps = {
  guildId: string
  id: string
  title: string
  description: string
  empty: string
  timers: TimerView[]
  /** Montrer le propriétaire (tableau du clan). */
  owners?: boolean
  /** Liste personnelle : « Arrêter » sur ses minuteurs, même hors du clan. */
  personal?: boolean
  /** Membre du clan : « Relancer » ses minuteurs. */
  canAct: boolean
  now: number
  /** Lien vers les fiches (`membre.fiche`). */
  sheets?: string | undefined
}

export const TimerList = ({
  guildId,
  id,
  title,
  description,
  empty,
  timers,
  owners = false,
  personal = false,
  canAct,
  now,
  sheets,
}: TimerListProps) => {
  const stop = useStopTimer(guildId)
  const relaunch = useRelaunchTimer(guildId)
  return (
    <Section id={id} title={title} description={description}>
      {timers.length === 0 ? (
        <EmptyState title={empty} icon={<Timer aria-hidden />} />
      ) : (
        <ul className="grid gap-2 sm:grid-cols-2">
          {timers.map((timer) => {
            const left = remainingSeconds(timer, now)
            const finished = timer.finishedAt !== null || left === 0
            return (
              <li key={timer.id} className="grid gap-2 rounded-xl border bg-card px-4 py-3 shadow-xs">
                <div className="flex flex-wrap items-center gap-2">
                  <span aria-hidden>{KIND_EMOJI[timer.kind]}</span>
                  <span className="min-w-0 truncate font-semibold text-ink">{timer.name}</span>
                  {finished ? (
                    <Badge variant="success">Prêt</Badge>
                  ) : (
                    <Badge variant="neutral" className="tabular-nums">
                      {durationLabel(left)}
                    </Badge>
                  )}
                </div>
                <div
                  className="h-1.5 overflow-hidden rounded-full bg-muted"
                  role="progressbar"
                  aria-label={`Avancement de ${timer.name}`}
                  aria-valuemin={0}
                  aria-valuemax={100}
                  aria-valuenow={Math.round(progress(timer, now) * 100)}
                >
                  <div className="h-full bg-brand" style={{ width: `${progress(timer, now) * 100}%` }} />
                </div>
                <p className="text-xs text-ink-subtle">
                  {finished ? 'Terminé' : 'Prêt'} à {formatTime(timer.dueAt)} · {durationLabel(timer.seconds)}
                  {timer.custom ? ' (à la main)' : ''}
                </p>
                {owners && <MemberName member={timer.owner} guildId={sheets} className="text-sm" />}
                {personal && timer.mine && (
                  <div className="flex flex-wrap gap-2">
                    {canAct && (
                      <Button
                        size="sm"
                        variant="outline"
                        disabled={relaunch.isPending}
                        onClick={() => relaunch.mutate(timer.id)}
                      >
                        <RotateCcw aria-hidden /> Relancer
                      </Button>
                    )}
                    <Button size="sm" variant="ghost" disabled={stop.isPending} onClick={() => stop.mutate(timer)}>
                      <Square aria-hidden /> Arrêter
                    </Button>
                  </div>
                )}
              </li>
            )
          })}
        </ul>
      )}
    </Section>
  )
}
