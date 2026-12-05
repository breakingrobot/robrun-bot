// Une sanction : nature, membre, motif, auteur, message privé, levée éventuelle.

import type { SanctionView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { formatDateTime } from '@/lib/format'
import { deliveryText, KIND_LABELS } from '@/lib/sanctions'
import { MemberName } from '@/molecules/MemberName'
import { LiftSanctionDialog } from '@/pages/sanctions/LiftSanctionDialog'

export type SanctionCardProps = {
  guildId: string
  sanction: SanctionView
  /** Lien vers les fiches (`membre.fiche`). */
  sheets: string | undefined
}

export const SanctionCard = ({ guildId, sanction, sheets }: SanctionCardProps) => {
  const lifted = sanction.liftedAt !== null
  const delivery = deliveryText(sanction)
  return (
    <li className="grid gap-2 rounded-xl border bg-card px-4 py-3 text-sm shadow-xs">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <Badge variant={sanction.kind === 'avertissement' ? 'danger' : 'neutral'}>{KIND_LABELS[sanction.kind]}</Badge>
        {lifted && <Badge variant="outline">Levée</Badge>}
        <MemberName member={sanction.member} guildId={sheets} />
        <span className="text-ink-muted">{formatDateTime(sanction.createdAt)}</span>
        <span className="text-ink-subtle">par {sanction.author.name}</span>
        {sanction.canLift && (
          <span className="ml-auto">
            <LiftSanctionDialog guildId={guildId} sanction={sanction} />
          </span>
        )}
      </div>
      <p className={lifted ? 'whitespace-pre-line text-ink-muted line-through' : 'whitespace-pre-line text-ink'}>
        {sanction.reason}
      </p>
      {delivery && <p className="text-xs text-ink-subtle">{delivery}</p>}
      {lifted && (
        <p className="text-xs text-ink-muted">
          Levée {sanction.liftedAt ? `le ${formatDateTime(sanction.liftedAt)}` : ''} par{' '}
          {sanction.liftedBy?.name ?? 'le staff'}
          {sanction.liftReason ? ` : ${sanction.liftReason}` : ''}
        </p>
      )}
    </li>
  )
}
