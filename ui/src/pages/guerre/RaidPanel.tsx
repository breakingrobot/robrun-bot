import type { RaidAlertView } from '@/api/types'
import { formatRelative } from '@/lib/format'
import { More, Panel } from '@/pages/guerre/Panel'

/** Alertes montrées au plus : la suite reste sur la page Alerte raid. */
const MAX_ALERTS = 3

export type RaidPanelProps = { alerts: RaidAlertView[]; now: number }

/** Alertes raid ouvertes, la plus récente d'abord, avec leurs défenseurs. */
export const RaidPanel = ({ alerts, now }: RaidPanelProps) => {
  const sorted = alerts.toSorted((a, b) => Date.parse(b.raisedAt) - Date.parse(a.raisedAt))
  return (
    <Panel title="Alertes raid" className={alerts.length > 0 ? 'border-danger bg-danger-soft' : undefined}>
      {alerts.length === 0 ? (
        <p className="text-xl text-ink-muted">Aucune alerte en cours</p>
      ) : (
        <ul className="grid gap-3">
          {sorted.slice(0, MAX_ALERTS).map((alert) => (
            <li key={alert.id}>
              <p className="truncate text-2xl font-bold text-danger">🚨 Base de {alert.teamName}</p>
              <p className="truncate text-lg text-ink">{alert.baseLabel}</p>
              <p className="truncate text-base text-ink-muted">
                {formatRelative(alert.raisedAt, now)} ·{' '}
                {alert.responders.length === 0
                  ? 'personne n’arrive encore'
                  : `arrivent : ${alert.responders.map((m) => m.name).join(', ')}`}
              </p>
            </li>
          ))}
        </ul>
      )}
      <More count={alerts.length - MAX_ALERTS} />
    </Panel>
  )
}
