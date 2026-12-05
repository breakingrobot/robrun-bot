import { ExternalLink, Siren, Volume2 } from 'lucide-react'

import { useRespondRaidAlert } from '@/api/queries-raid'
import type { RaidAlertView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { Button } from '@/atoms/Button'
import { formatRelative, formatTime, plural } from '@/lib/format'
import { alertStage } from '@/lib/raid'
import type { AlertStage } from '@/lib/raid'
import { MemberName } from '@/molecules/MemberName'
import { CloseAlertDialog } from '@/pages/raid/CloseAlertDialog'

export type AlertCardProps = {
  guildId: string
  alert: RaidAlertView
  /** Membre du clan : répondre « J'arrive », clore (un admin hors du clan regarde). */
  canAct: boolean
  /** Lien vers les fiches (`membre.fiche`). */
  sheets: string | undefined
  now: number
}

const stageText = (stage: AlertStage, escalatedAt: string | null): string => {
  switch (stage.kind) {
    case 'warned': {
      const warned =
        stage.warned > 0 ? `${plural(stage.warned, 'défenseur en jeu prévenu', 'défenseurs en jeu prévenus')} · ` : ''
      return stage.callIn > 0
        ? `${warned}appel au rôle Défense dans ${stage.callIn} s`
        : `${warned}appel au rôle Défense…`
    }
    case 'answered': {
      return 'Des défenseurs arrivent : pas d’appel au rôle.'
    }
    case 'called': {
      return escalatedAt ? `Rôle Défense appelé à ${formatTime(escalatedAt)}.` : 'Rôle Défense appelé.'
    }
    case 'closed': {
      return 'Alerte close.'
    }
  }
}

/** Une alerte en cours : base, qui l'a lancée, étape de l'appel, défenseurs, actions. */
export const AlertCard = ({ guildId, alert, canAct, sheets, now }: AlertCardProps) => {
  const respond = useRespondRaidAlert(guildId)
  const stage = alertStage(alert, now)
  return (
    <article
      className="grid gap-3 rounded-xl border border-danger/40 bg-card px-4 py-3 shadow-xs"
      aria-label={`Raid sur la base « ${alert.teamName} »`}
    >
      <header className="flex flex-wrap items-start gap-2">
        <Siren aria-hidden className="mt-0.5 size-5 text-danger" />
        <div className="min-w-0 flex-1">
          <h3 className="font-semibold text-ink">Raid sur la base « {alert.teamName} »</h3>
          <p className="text-sm text-ink-muted">{alert.baseLabel}</p>
        </div>
        <Badge variant="danger">{formatRelative(alert.raisedAt, now)}</Badge>
      </header>

      <p className="text-sm text-ink-muted">
        Lancée par {alert.raisedBy.name} · {stageText(stage, alert.escalatedAt)}
      </p>

      <div className="grid gap-1 text-sm">
        <span className="font-medium text-ink">J’arrive ({alert.responders.length})</span>
        {alert.responders.length === 0 ? (
          <span className="text-ink-subtle">Personne pour l’instant.</span>
        ) : (
          <ul className="flex flex-wrap gap-x-4 gap-y-1">
            {alert.responders.map((member) => (
              <li key={member.id}>
                <MemberName member={member} guildId={sheets} />
              </li>
            ))}
          </ul>
        )}
      </div>

      <footer className="flex flex-wrap items-center gap-2">
        {canAct && !alert.mine && (
          <Button size="sm" disabled={respond.isPending} onClick={() => respond.mutate(alert.id)}>
            J’arrive
          </Button>
        )}
        {alert.mine && <Badge variant="success">Vous arrivez</Badge>}
        {canAct && alert.canClose && <CloseAlertDialog guildId={guildId} alert={alert} />}
        {alert.voiceChannelId && (
          <span className="inline-flex items-center gap-1 text-xs text-ink-muted">
            <Volume2 aria-hidden className="size-3.5" /> Vocal de défense ouvert
          </span>
        )}
        {alert.messageUrl && (
          <a
            href={alert.messageUrl}
            target="_blank"
            rel="noreferrer"
            className="tap ml-auto inline-flex items-center gap-1 text-xs text-brand hover:underline"
          >
            Message sur Discord <ExternalLink aria-hidden className="size-3" />
          </a>
        )}
      </footer>
    </article>
  )
}
