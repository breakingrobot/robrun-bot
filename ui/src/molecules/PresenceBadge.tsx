import type { SteamPresence } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import type { BadgeVariant } from '@/atoms/Badge'
import { PRESENCE_LABELS } from '@/lib/clan'

const VARIANTS: Record<SteamPresence['state'], BadgeVariant> = {
  ingame: 'success',
  other: 'warning',
  online: 'user',
  offline: 'neutral',
  private: 'outline',
}

export type PresenceBadgeProps = { presence: SteamPresence | null }

/** État Steam d'un membre ; « — » quand le compte n'est pas lié ou qu'il est masqué. */
export const PresenceBadge = ({ presence }: PresenceBadgeProps) =>
  presence ? (
    <Badge variant={VARIANTS[presence.state]} title={presence.gameName ?? undefined}>
      {presence.state === 'other' && presence.gameName ? presence.gameName : PRESENCE_LABELS[presence.state]}
    </Badge>
  ) : (
    <span className="text-ink-subtle">—</span>
  )
