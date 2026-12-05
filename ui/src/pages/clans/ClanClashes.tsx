// Historique des affrontements : saisies du staff, alertes raid et ops closes qui nomment le clan.

import { Trash2 } from 'lucide-react'

import { useDeleteClanClash } from '@/api/queries-clans'
import type { ClanClashView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { Button } from '@/atoms/Button'
import { OUTCOME_LABELS, SOURCE_LABELS } from '@/lib/clans'
import { formatDateTime } from '@/lib/format'
import { Section } from '@/molecules/Section'
import { OUTCOME_TONES } from '@/pages/clans/clans-tones'
import { ClashDialog } from '@/pages/clans/ClashDialog'

export type ClanClashesProps = { guildId: string; clanId: string; clashes: ClanClashView[]; canWrite: boolean }

export const ClanClashes = ({ guildId, clanId, clashes, canWrite }: ClanClashesProps) => {
  const remove = useDeleteClanClash(guildId)
  return (
    <Section
      id="affrontements"
      title="Affrontements"
      description="Alertes raid et ops qui nomment le clan (tag ou nom complet), et saisies du staff."
      actions={canWrite ? <ClashDialog guildId={guildId} clanId={clanId} /> : undefined}
    >
      {clashes.length === 0 ? (
        <p className="text-sm text-ink-muted">Aucun affrontement connu.</p>
      ) : (
        <ul className="grid gap-2">
          {clashes.map((clash) => (
            <li
              key={`${clash.source}-${clash.sourceId}`}
              className="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-xl border bg-card px-4 py-2.5 text-sm shadow-xs"
            >
              {clash.outcome && <Badge variant={OUTCOME_TONES[clash.outcome]}>{OUTCOME_LABELS[clash.outcome]}</Badge>}
              <span className="font-medium text-ink">{clash.title}</span>
              <span className="text-ink-muted">{formatDateTime(clash.at)}</span>
              <span className="text-xs text-ink-subtle">{SOURCE_LABELS[clash.source]}</span>
              {clash.note && <span className="basis-full text-ink-muted">{clash.note}</span>}
              {canWrite && clash.source === 'manuel' && (
                <Button
                  size="sm"
                  variant="ghost"
                  className="tap ml-auto"
                  disabled={remove.isPending}
                  aria-label="Retirer l’affrontement"
                  onClick={() => remove.mutate({ clanId, clashId: clash.sourceId })}
                >
                  <Trash2 aria-hidden />
                </Button>
              )}
            </li>
          ))}
        </ul>
      )}
    </Section>
  )
}
