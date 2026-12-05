import type { ReactNode } from 'react'

import { cn } from '@/lib/utils'

export type PanelProps = { title: string; label?: string; className?: string | undefined; children: ReactNode }

/** Encadré de l'écran de guerre : titre lisible de loin ; sur grand écran, contenu coupé plutôt que défilant. */
export const Panel = ({ title, label, className, children }: PanelProps) => (
  <section
    aria-label={label ?? title}
    className={cn('flex flex-col gap-3 rounded-xl border bg-card p-4 lg:min-h-0 lg:overflow-hidden', className)}
  >
    <h2 className="text-sm font-semibold tracking-wide text-ink-muted uppercase">{title}</h2>
    {children}
  </section>
)

/** « … et 3 de plus » sous une liste coupée. */
export const More = ({ count }: { count: number }) =>
  count > 0 ? <p className="text-base text-ink-muted">… et {count} de plus</p> : null

/** Chargement ou erreur d'un encadré : une alerte invisible ne doit pas passer pour une absence d'alerte. */
export const PanelStatus = ({ state, error }: { state: 'loading' | 'error'; error: string }) =>
  state === 'loading' ? (
    <p className="text-xl text-ink-muted">Chargement…</p>
  ) : (
    <p role="alert" className="text-xl font-semibold text-danger">
      {error} : nouvel essai dans un instant.
    </p>
  )

/** Noms à la suite, coupés au-delà de `max` (« Ana, Bob et 4 de plus »). */
export const names = (list: readonly { name: string }[], max: number): string => {
  const shown = list.slice(0, max).map((m) => m.name)
  return list.length > max ? `${shown.join(', ')} et ${list.length - max} de plus` : shown.join(', ')
}
