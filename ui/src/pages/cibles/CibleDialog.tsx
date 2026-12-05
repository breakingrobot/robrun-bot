// Fiche d'une cible : captures en grand, emplacement, notes, statut ; corrections (auteur ou `cible.gerer`) et
// conversion en op de raid (`op.creer`) tant que la cible n'est pas close au wipe.

import { Link } from '@tanstack/react-router'
import { ExternalLink, Pencil } from 'lucide-react'
import { useState } from 'react'

import { captureSrc, useSetCibleStatus } from '@/api/queries-cibles'
import type { CibleStatus, CibleView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { Button } from '@/atoms/Button'
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/atoms/Dialog'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/atoms/Select'
import { STATUS_LABELS, STATUS_ORDER } from '@/lib/cibles'
import { formatDateTime } from '@/lib/format'
import { CibleEditForm } from '@/pages/cibles/CibleEditForm'
import { CibleOpForm } from '@/pages/cibles/CibleOpForm'
import { STATUS_TONES } from '@/pages/cibles/cibles-tones'

export type CibleDialogProps = {
  guildId: string
  cible: CibleView
  /** Membre du clan : voter, corriger ses fiches, convertir. */
  canAct: boolean
  /** `op.creer`. */
  canCreateOp: boolean
  onClose: () => void
}

export const CibleDialog = ({ guildId, cible, canAct, canCreateOp, onClose }: CibleDialogProps) => {
  const [editing, setEditing] = useState(false)
  const status = useSetCibleStatus(guildId)
  const open = cible.closedAt === null
  return (
    <Dialog open onOpenChange={(next) => !next && onClose()}>
      <DialogContent className="max-h-[90dvh] overflow-y-auto sm:max-w-3xl">
        <DialogHeader>
          <DialogTitle className="flex flex-wrap items-center gap-2">
            {cible.name}
            <Badge variant={STATUS_TONES[cible.status]}>{STATUS_LABELS[cible.status]}</Badge>
            {!open && <Badge variant="neutral">Close au wipe</Badge>}
          </DialogTitle>
          <DialogDescription>{[cible.label, cible.serverId].filter(Boolean).join(' · ')}</DialogDescription>
        </DialogHeader>
        <div className="grid gap-3 sm:grid-cols-2">
          {cible.captures.map((position) => (
            <a
              key={position}
              href={captureSrc(guildId, cible.id, position)}
              target="_blank"
              rel="noreferrer"
              className="block overflow-hidden rounded-lg border bg-muted"
            >
              <img
                src={captureSrc(guildId, cible.id, position)}
                alt={`Capture ${position} de ${cible.name}`}
                loading="lazy"
                className="w-full object-contain"
              />
            </a>
          ))}
        </div>
        {editing ? (
          <CibleEditForm guildId={guildId} cible={cible} onDone={() => setEditing(false)} />
        ) : (
          <dl className="grid gap-x-6 gap-y-2 text-sm sm:grid-cols-[auto_1fr]">
            <dt className="text-ink-muted">Clan</dt>
            <dd>{cible.clan ?? '—'}</dd>
            <dt className="text-ink-muted">Intéressés</dt>
            <dd>{cible.votes}</dd>
            <dt className="text-ink-muted">Repérée</dt>
            <dd>
              par {cible.createdBy.name}, {formatDateTime(cible.createdAt)}
            </dd>
            <dt className="text-ink-muted">Mise à jour</dt>
            <dd>
              par {cible.updatedBy.name}, {formatDateTime(cible.updatedAt)}
            </dd>
            {cible.notes && (
              <>
                <dt className="text-ink-muted">Notes</dt>
                <dd className="break-words whitespace-pre-line">{cible.notes}</dd>
              </>
            )}
          </dl>
        )}
        <div className="flex flex-wrap items-center gap-2">
          {cible.canEdit && !editing && (
            <>
              <Select
                value={cible.status}
                disabled={status.isPending}
                onValueChange={(value) => status.mutate({ cibleId: cible.id, status: value as CibleStatus })}
              >
                <SelectTrigger aria-label="Statut de la cible" className="w-full sm:w-40">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {STATUS_ORDER.map((item) => (
                    <SelectItem key={item} value={item}>
                      {STATUS_LABELS[item]}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
              <Button size="sm" variant="outline" onClick={() => setEditing(true)}>
                <Pencil aria-hidden /> Modifier la fiche
              </Button>
            </>
          )}
          {cible.opId !== null && (
            <Button asChild size="sm" variant="ghost">
              <Link to="/serveurs/$guildId/ops" params={{ guildId }}>
                Voir les ops
              </Link>
            </Button>
          )}
          {cible.threadUrl && (
            <Button asChild size="sm" variant="ghost">
              <a href={cible.threadUrl} target="_blank" rel="noreferrer">
                <ExternalLink aria-hidden /> Fiche sur Discord
              </a>
            </Button>
          )}
        </div>
        {open && canAct && canCreateOp && !editing && <CibleOpForm guildId={guildId} cibleId={cible.id} />}
      </DialogContent>
    </Dialog>
  )
}
