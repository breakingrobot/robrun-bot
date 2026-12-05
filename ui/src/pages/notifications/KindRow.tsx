// Un type de notification : façon d'être prévenu (message privé, mention, rien) pour soi, ou défaut du serveur
// pour le staff. Les types imposés (rappels d'op) s'affichent sans choix.

import { useSetNotificationChoice, useSetNotificationDefault } from '@/api/queries-notifications'
import type { NotificationDelivery, NotificationKindView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { ToggleGroup, ToggleGroupItem } from '@/atoms/ToggleGroup'
import { DELIVERIES, deliveryLabel, kindSource } from '@/lib/notifications'

/** Valeur du groupe pour « revenir au défaut ». */
const RESET = 'defaut'

export type KindRowProps = {
  guildId: string
  kind: NotificationKindView
  /** `me` : réglage personnel ; `server` : défaut du serveur (staff). */
  scope: 'me' | 'server'
  disabled: boolean
}

export const KindRow = ({ guildId, kind, scope, disabled }: KindRowProps) => {
  const mine = useSetNotificationChoice(guildId)
  const server = useSetNotificationDefault(guildId)
  const mutation = scope === 'me' ? mine : server
  const current = scope === 'me' ? kind.choice : kind.staffDefault
  // Ce que donne « revenir au défaut » : le défaut du serveur pour soi, celui d'usine pour le staff.
  const fallback = scope === 'me' ? (kind.staffDefault ?? kind.factoryDefault) : kind.factoryDefault
  // Libellé visible court (mobile) ; le nom accessible et l'infobulle disent ce que donne le défaut.
  const resetShort = scope === 'me' ? 'Défaut' : 'Usine'
  const resetLabel = `${resetShort} (${deliveryLabel(fallback).toLowerCase()})`
  const choose = (value: string) => {
    // Un second clic sur l'option active la décoche : rien à enregistrer.
    if (!value) return
    const delivery = value === RESET ? null : (value as NotificationDelivery)
    mutation.mutate({ kind: kind.kind, delivery })
  }
  return (
    <li className="flex flex-col gap-3 py-4 first:pt-0 last:pb-0 md:flex-row md:items-center md:justify-between">
      <div className="min-w-0">
        <p className="font-medium text-ink">{kind.label}</p>
        <p className="text-sm text-ink-muted">{kind.description}</p>
        {scope === 'me' && (
          <p className="mt-1 text-xs text-ink-subtle">
            {kind.imposed ? (
              <Badge variant="secondary">{kindSource(kind)}</Badge>
            ) : (
              <>
                {kindSource(kind)} · {deliveryLabel(kind.effective)}
              </>
            )}
          </p>
        )}
      </div>
      {!kind.imposed && (
        <ToggleGroup
          type="single"
          aria-label={kind.label}
          value={current ?? RESET}
          onValueChange={choose}
          disabled={disabled || mutation.isPending}
          className="grid-cols-2 md:shrink-0"
        >
          {DELIVERIES.map((delivery) => (
            <ToggleGroupItem key={delivery} value={delivery}>
              {deliveryLabel(delivery)}
            </ToggleGroupItem>
          ))}
          <ToggleGroupItem value={RESET} aria-label={resetLabel} title={resetLabel}>
            {resetShort}
          </ToggleGroupItem>
        </ToggleGroup>
      )}
    </li>
  )
}
