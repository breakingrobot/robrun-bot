// Une annonce Steam : titre, date, état de la publication, résumé du staff, patch note dépliable.

import { ExternalLink, MessageSquare, NotebookPen } from 'lucide-react'

import type { AnnonceStatus, AnnonceView } from '@/api/types'
import { Badge } from '@/atoms/Badge'
import type { BadgeVariant } from '@/atoms/Badge'
import { STATUS_LABELS } from '@/lib/annonces'
import { formatDate, formatLongDate } from '@/lib/format'
import { RichHtml } from '@/molecules/RichHtml'
import { SummaryDialog } from '@/pages/annonces/SummaryDialog'

export type AnnonceCardProps = {
  guildId: string
  annonce: AnnonceView
  /** `annonces.gerer` et du clan : rédiger le résumé. */
  canManage: boolean
  /** Patch note dépliée d'office (la plus récente). */
  expanded?: boolean
}

const STATUS_TONES: Record<AnnonceStatus, BadgeVariant> = {
  publiee: 'success',
  a_publier: 'warning',
  historique: 'neutral',
}

const linkClass = 'tap inline-flex items-center gap-1 text-sm text-primary underline-offset-4 hover:underline'

export const AnnonceCard = ({ guildId, annonce, canManage, expanded = false }: AnnonceCardProps) => (
  <article
    className="grid gap-3 rounded-xl border bg-card px-4 py-3 shadow-xs"
    aria-labelledby={`annonce-${annonce.id}`}
  >
    <header className="flex flex-wrap items-start gap-2">
      <div className="min-w-0 flex-1">
        <h3 id={`annonce-${annonce.id}`} className="font-semibold break-words text-ink">
          {annonce.title}
        </h3>
        <p className="text-sm text-ink-muted">
          <time dateTime={annonce.publishedAt} title={formatLongDate(annonce.publishedAt)}>
            {formatDate(annonce.publishedAt)}
          </time>
          {annonce.author && ` · ${annonce.author}`}
        </p>
      </div>
      <Badge variant={STATUS_TONES[annonce.status]}>{STATUS_LABELS[annonce.status]}</Badge>
    </header>
    {annonce.summary && (
      <section className="rounded-lg bg-muted px-3 py-2 text-sm" aria-label="Résumé du staff">
        <p className="mb-1 flex items-center gap-1.5 font-medium text-ink">
          <NotebookPen aria-hidden className="size-4" /> En bref
          {annonce.summaryBy && <span className="font-normal text-ink-muted">· {annonce.summaryBy.name}</span>}
        </p>
        <p className="whitespace-pre-line text-ink">{annonce.summary}</p>
      </section>
    )}
    <details className="text-sm" open={expanded}>
      <summary className="tap cursor-pointer text-ink-muted">Patch note complète (en anglais)</summary>
      {annonce.imageUrl && (
        <img src={annonce.imageUrl} alt="" loading="lazy" className="mt-2 max-h-64 w-full rounded-lg object-cover" />
      )}
      <RichHtml html={annonce.bodyHtml} className="mt-2 break-words" />
    </details>
    <footer className="flex flex-wrap items-center gap-x-4 gap-y-2">
      <a href={annonce.url} target="_blank" rel="noreferrer" className={linkClass}>
        <ExternalLink aria-hidden className="size-4" /> Voir sur Steam
      </a>
      {annonce.messageUrl && (
        <a href={annonce.messageUrl} target="_blank" rel="noreferrer" className={linkClass}>
          <MessageSquare aria-hidden className="size-4" /> Message Discord
        </a>
      )}
      {canManage && (
        <span className="ml-auto">
          <SummaryDialog guildId={guildId} annonce={annonce} />
        </span>
      )}
    </footer>
  </article>
)
