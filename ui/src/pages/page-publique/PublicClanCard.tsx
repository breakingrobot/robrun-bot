// Page publique du clan telle que le public la voit (aussi l'aperçu de l'éditeur) : texte brut, jamais de HTML.

import { ExternalLink, Users } from 'lucide-react'

import type { PublicPage } from '@/api/types'
import { Button } from '@/atoms/Button'
import { Card } from '@/atoms/Card'
import { paragraphs } from '@/lib/page-publique'

export type PublicClanCardProps = {
  page: PublicPage
  /** `h2` dans l'aperçu de l'éditeur, sous le titre de la page. */
  heading?: 'h1' | 'h2'
}

export const PublicClanCard = ({ page, heading: Heading = 'h1' }: PublicClanCardProps) => (
  <Card className="items-center gap-5 px-5 py-8 text-center sm:px-10">
    {page.logoUrl ? (
      <img
        src={page.logoUrl}
        alt={`Logo de ${page.name}`}
        className="size-24 rounded-2xl object-cover"
        referrerPolicy="no-referrer"
      />
    ) : (
      <div aria-hidden className="grid size-24 place-items-center rounded-2xl bg-muted text-3xl font-semibold">
        {[...page.name][0]?.toUpperCase()}
      </div>
    )}
    <div className="grid gap-2">
      <Heading className="text-2xl font-semibold text-balance wrap-anywhere sm:text-3xl">{page.name}</Heading>
      {page.headcount !== null && (
        <p className="inline-flex items-center justify-center gap-1.5 text-sm text-ink-muted">
          <Users aria-hidden className="size-4" />
          {page.headcount} {page.headcount > 1 ? 'membres' : 'membre'}
        </p>
      )}
    </div>
    {paragraphs(page.text).map((paragraph, index) => (
      // oxlint-disable-next-line react/no-array-index-key -- paragraphes figés, sans identifiant
      <p key={index} className="max-w-prose text-left text-pretty wrap-anywhere whitespace-pre-line">
        {paragraph}
      </p>
    ))}
    {page.applyUrl && (
      <div className="grid gap-2">
        <Button asChild size="lg">
          <a href={page.applyUrl} target="_blank" rel="noopener noreferrer">
            Postuler <ExternalLink aria-hidden />
          </a>
        </Button>
        <p className="max-w-prose text-xs text-ink-subtle">
          Rejoignez le serveur Discord, puis écrivez en message privé au bot : votre candidature ouvre un ticket que le
          staff examine.
        </p>
      </div>
    )}
  </Card>
)
