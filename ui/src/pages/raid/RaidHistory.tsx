import type { RaidAlertView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { formatDateTime, plural } from '@/lib/format'
import { OUTCOME_LABELS } from '@/lib/raid'
import { Section } from '@/molecules/Section'
import { OUTCOME_TONES } from '@/pages/raid/raid-tones'

export type RaidHistoryProps = { alerts: RaidAlertView[] }

/** Dernières alertes closes : base, issue, attaquant, défenseurs venus. */
export const RaidHistory = ({ alerts }: RaidHistoryProps) =>
  alerts.length === 0 ? null : (
    <Section id="historique" title="Historique" description="Les trente dernières alertes closes.">
      <ul className="grid gap-2">
        {alerts.map((alert) => (
          <li
            key={alert.id}
            className="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-xl border bg-card px-4 py-2.5 text-sm shadow-xs"
          >
            <span className="font-medium text-ink">{alert.teamName}</span>
            <span className="text-ink-muted">{formatDateTime(alert.raisedAt)}</span>
            {alert.outcome ? (
              <Badge variant={OUTCOME_TONES[alert.outcome]}>{OUTCOME_LABELS[alert.outcome]}</Badge>
            ) : (
              <Badge variant="outline">Close d’office</Badge>
            )}
            {alert.attacker && <span className="text-ink">par {alert.attacker}</span>}
            <span className="text-ink-muted">
              {alert.responders.length === 0
                ? 'Aucun défenseur venu'
                : plural(alert.responders.length, 'défenseur venu', 'défenseurs venus')}
            </span>
            {alert.closedBy && <span className="text-ink-subtle">close par {alert.closedBy.name}</span>}
          </li>
        ))}
      </ul>
    </Section>
  )
