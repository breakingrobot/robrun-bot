// Annonces du staff déjà publiées : rendu comme sur Discord, auteur, salon, date, lien vers le message.

import { MessageSquare } from 'lucide-react'

import type { StaffAnnonceView } from '@/api/types'
import { formatDate, formatLongDate } from '@/lib/format'
import { RichHtml } from '@/molecules/RichHtml'
import { StaffEmbed } from '@/pages/annonces/StaffEmbed'

export type StaffHistoryProps = { items: StaffAnnonceView[] }

const linkClass = 'tap inline-flex items-center gap-1 text-sm text-primary underline-offset-4 hover:underline'

export const StaffHistory = ({ items }: StaffHistoryProps) => (
  <div className="grid gap-4">
    {items.map((annonce) => (
      <article
        key={annonce.id}
        className="grid gap-3 rounded-xl border bg-card px-4 py-3 shadow-xs"
        aria-label={annonce.title}
      >
        <StaffEmbed title={annonce.title} color={annonce.color} mention={annonce.mention} imageUrl={annonce.imageUrl}>
          <RichHtml html={annonce.bodyHtml} />
        </StaffEmbed>
        <footer className="flex flex-wrap items-center gap-x-4 gap-y-2 text-sm text-ink-muted">
          <span>
            {annonce.author.name} · #{annonce.channelName ?? 'salon supprimé'} ·{' '}
            <time dateTime={annonce.postedAt} title={formatLongDate(annonce.postedAt)}>
              {formatDate(annonce.postedAt)}
            </time>
          </span>
          <a href={annonce.messageUrl} target="_blank" rel="noreferrer" className={linkClass}>
            <MessageSquare aria-hidden className="size-4" /> Message Discord
          </a>
        </footer>
      </article>
    ))}
  </div>
)
