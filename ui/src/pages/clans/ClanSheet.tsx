// Fiche d'un clan en panneau latéral : statut (Leads), nom et tag (Lieutenants), notes du staff, historique.

import { useQuery } from '@tanstack/react-query'
import { Trash2 } from 'lucide-react'

import { clanQuery, useDeleteClan } from '@/api/queries-clans'
import type { ClanDetailView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { Button } from '@/atoms/Button'
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from '@/atoms/Sheet'
import { clanLabel, STATUS_LABELS, tallyLabel } from '@/lib/clans'
import { formatDate } from '@/lib/format'
import { ConfirmAction } from '@/molecules/ConfirmAction'
import { QueryError } from '@/molecules/QueryError'
import { TableSkeleton } from '@/molecules/TableSkeleton'
import { ClanClashes } from '@/pages/clans/ClanClashes'
import { ClanDialog } from '@/pages/clans/ClanDialog'
import { ClanNotes } from '@/pages/clans/ClanNotes'
import { STATUS_TONES } from '@/pages/clans/clans-tones'
import { StatusPicker } from '@/pages/clans/StatusPicker'

export type ClanSheetProps = {
  guildId: string
  /** `null` : panneau fermé. */
  clanId: string | null
  canAct: boolean
  onClose: () => void
}

const Body = ({
  guildId,
  detail,
  canAct,
  onClose,
}: { guildId: string; detail: ClanDetailView } & Pick<ClanSheetProps, 'canAct' | 'onClose'>) => {
  const { clan } = detail
  const manage = canAct && detail.canManage
  const status = canAct && detail.canSetStatus
  const remove = useDeleteClan(guildId)
  return (
    <div className="grid gap-6 overflow-y-auto px-4 pb-6">
      <div className="flex flex-wrap items-center gap-2">
        {status ? (
          <StatusPicker guildId={guildId} clanId={clan.id} status={clan.status} />
        ) : (
          <Badge variant={STATUS_TONES[clan.status]}>{STATUS_LABELS[clan.status]}</Badge>
        )}
        <span className="text-sm text-ink-muted">depuis le {formatDate(clan.statusChangedAt)}</span>
      </div>
      <p className="text-sm text-ink">{tallyLabel(detail.tally)}</p>
      {(manage || status) && (
        <div className="flex flex-wrap gap-2">
          {manage && <ClanDialog guildId={guildId} clan={clan} canSetStatus={false} />}
          {status && (
            <ConfirmAction
              trigger={
                <Button size="sm" variant="outline">
                  <Trash2 aria-hidden /> Supprimer
                </Button>
              }
              title={`Supprimer ${clanLabel(clan)} ?`}
              description="La fiche, ses notes et les affrontements saisis disparaissent. Les alertes et les ops restent."
              confirm="Supprimer la fiche"
              pending={remove.isPending}
              onConfirm={() => remove.mutate(clan.id, { onSuccess: onClose })}
            />
          )}
        </div>
      )}
      <ClanNotes guildId={guildId} clanId={clan.id} notes={detail.notes} canWrite={manage} />
      <ClanClashes guildId={guildId} clanId={clan.id} clashes={detail.clashes} canWrite={manage} />
    </div>
  )
}

export const ClanSheet = ({ guildId, clanId, canAct, onClose }: ClanSheetProps) => {
  const query = useQuery({ ...clanQuery(guildId, clanId ?? ''), enabled: clanId !== null })
  return (
    <Sheet
      open={clanId !== null}
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
    >
      <SheetContent className="sm:max-w-xl">
        <SheetHeader>
          <SheetTitle>{query.data ? clanLabel(query.data.clan) : 'Clan'}</SheetTitle>
          <SheetDescription>Notes du staff et affrontements : à garder dans le clan.</SheetDescription>
        </SheetHeader>
        {query.isPending ? (
          <div className="px-4">
            <TableSkeleton rows={4} />
          </div>
        ) : query.isError ? (
          <div className="px-4">
            <QueryError error={query.error} retry={() => void query.refetch()} />
          </div>
        ) : (
          <Body guildId={guildId} detail={query.data} canAct={canAct} onClose={onClose} />
        )}
      </SheetContent>
    </Sheet>
  )
}
