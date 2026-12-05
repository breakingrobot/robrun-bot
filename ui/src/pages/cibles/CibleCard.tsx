import { ImageOff, ThumbsUp } from 'lucide-react'

import { captureSrc, useSetCibleInterest } from '@/api/queries-cibles'
import type { CibleView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import { Button } from '@/atoms/Button'
import { STATUS_LABELS } from '@/lib/cibles'
import { STATUS_TONES } from '@/pages/cibles/cibles-tones'

export type CibleCardProps = {
  guildId: string
  cible: CibleView
  /** Membre du clan : voter (un admin hors du clan regarde). */
  canAct: boolean
  onOpen: (cibleId: string) => void
}

/** Une cible de la galerie : première capture, emplacement, statut, intérêt. */
export const CibleCard = ({ guildId, cible, canAct, onOpen }: CibleCardProps) => {
  const interest = useSetCibleInterest(guildId)
  const [first] = cible.captures
  const open = cible.closedAt === null
  return (
    <article className="grid overflow-hidden rounded-xl border bg-card shadow-xs" aria-label={cible.name}>
      <button
        type="button"
        className="block aspect-video w-full bg-muted"
        onClick={() => onOpen(cible.id)}
        aria-label={`Voir la fiche de ${cible.name}`}
      >
        {first === undefined ? (
          <span className="flex size-full items-center justify-center text-ink-subtle">
            <ImageOff aria-hidden className="size-6" />
          </span>
        ) : (
          <img
            src={captureSrc(guildId, cible.id, first)}
            alt={`Capture ${first} de ${cible.name}`}
            loading="lazy"
            className="size-full object-cover"
          />
        )}
      </button>
      <div className="grid gap-2 px-4 py-3">
        <header className="flex flex-wrap items-start gap-2">
          <h3 className="min-w-0 flex-1 font-semibold break-words text-ink">{cible.name}</h3>
          <Badge variant={STATUS_TONES[cible.status]}>{STATUS_LABELS[cible.status]}</Badge>
          {!open && <Badge variant="neutral">Close au wipe</Badge>}
        </header>
        <p className="text-sm text-ink-muted">{cible.label}</p>
        <p className="text-xs text-ink-subtle">
          {[cible.serverId, cible.clan ? `Clan ${cible.clan}` : null, `repérée par ${cible.createdBy.name}`]
            .filter(Boolean)
            .join(' · ')}
        </p>
        {open && canAct ? (
          <Button
            size="sm"
            variant={cible.mine ? 'default' : 'outline'}
            className="justify-self-start"
            aria-pressed={cible.mine}
            disabled={interest.isPending}
            onClick={() => interest.mutate({ cibleId: cible.id, interested: !cible.mine })}
          >
            <ThumbsUp aria-hidden /> Intéressé · {cible.votes}
          </Button>
        ) : (
          <span className="inline-flex items-center gap-1 text-xs text-ink-muted">
            <ThumbsUp aria-hidden className="size-3.5" /> {cible.votes} intéressé{cible.votes > 1 ? 's' : ''}
          </span>
        )}
      </div>
    </article>
  )
}
