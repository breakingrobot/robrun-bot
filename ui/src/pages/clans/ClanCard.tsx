import { NotebookPen } from 'lucide-react'

import type { ClanSummaryView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { clanLabel, STATUS_LABELS, tallyLabel } from '@/lib/clans'
import { formatDate, plural } from '@/lib/format'
import { STATUS_TONES } from '@/pages/clans/clans-tones'

export type ClanCardProps = { clan: ClanSummaryView; onOpen: (clanId: string) => void }

/** Un clan dans la liste : statut, bilan, notes ; un clic ouvre sa fiche. */
export const ClanCard = ({ clan, onOpen }: ClanCardProps) => (
  <li>
    <button
      type="button"
      onClick={() => onOpen(clan.id)}
      className="grid w-full gap-1.5 rounded-xl border bg-card px-4 py-3 text-left text-sm shadow-xs transition-colors hover:bg-accent focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none"
    >
      <span className="flex flex-wrap items-center gap-2">
        <span className="font-medium text-ink">{clanLabel(clan)}</span>
        <Badge variant={STATUS_TONES[clan.status]}>{STATUS_LABELS[clan.status]}</Badge>
      </span>
      <span className="text-ink-muted">{tallyLabel(clan.tally)}</span>
      <span className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-ink-subtle">
        {clan.lastClashAt && <span>Dernier affrontement le {formatDate(clan.lastClashAt)}</span>}
        {clan.notes > 0 && (
          <span className="inline-flex items-center gap-1">
            <NotebookPen aria-hidden className="size-3" /> {plural(clan.notes, 'note')}
          </span>
        )}
      </span>
    </button>
  </li>
)
