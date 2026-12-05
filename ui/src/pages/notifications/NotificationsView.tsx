// Notifications personnelles : façon d'être prévenu type par type, heures de silence, et défauts du serveur pour
// le staff (`notifications.defauts`).

import type { NotificationSettings } from '@/api/types'
import { Card, CardContent } from '@/atoms/Card'
import { Section } from '@/molecules/Section'
import { KindRow } from '@/pages/notifications/KindRow'
import { QuietHoursCard } from '@/pages/notifications/QuietHoursCard'

export type NotificationsViewProps = { guildId: string; settings: NotificationSettings }

export const NotificationsView = ({ guildId, settings }: NotificationsViewProps) => {
  const locked = !settings.canAdjust
  return (
    <>
      <Section
        id="types"
        title="Vos notifications"
        description="Message privé, mention dans le salon concerné, ou rien. Sans salon pour la mention, le bot écrit en privé."
      >
        {locked && (
          <p className="mb-3 text-sm text-ink-muted">
            Réservé aux membres du clan : rien n’est enregistré au nom d’une personne extérieure.
          </p>
        )}
        <Card>
          <CardContent>
            <ul className="divide-y divide-border">
              {settings.kinds.map((kind) => (
                <KindRow key={kind.kind} guildId={guildId} kind={kind} scope="me" disabled={locked} />
              ))}
            </ul>
          </CardContent>
        </Card>
      </Section>
      <Section
        id="silence"
        title="Heures de silence"
        description="Rien n’arrive pendant ce créneau, sauf les rappels des ops où vous venez."
      >
        <QuietHoursCard guildId={guildId} quiet={settings.quiet} disabled={locked} />
      </Section>
      {settings.canEditDefaults && (
        <Section
          id="defauts"
          title="Défauts du serveur"
          description="S’appliquent aux membres qui n’ont rien choisi. Chaque changement est noté au journal du staff."
        >
          <Card>
            <CardContent>
              <ul className="divide-y divide-border">
                {settings.kinds
                  .filter((kind) => !kind.imposed)
                  .map((kind) => (
                    <KindRow key={kind.kind} guildId={guildId} kind={kind} scope="server" disabled={false} />
                  ))}
              </ul>
            </CardContent>
          </Card>
        </Section>
      )}
    </>
  )
}
