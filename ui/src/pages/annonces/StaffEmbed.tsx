// Rendu d'une annonce du staff comme sur Discord : mention au-dessus, bandeau de couleur, titre, texte, image.

import { ImageIcon } from 'lucide-react'
import type { ReactNode } from 'react'

import { colorHex, previewableImage } from '@/lib/annonces-staff'

export type StaffEmbedProps = {
  title: string
  color: number
  /** `@here`, `@everyone`, `@Rôle` ; `null` : personne n'est notifié. */
  mention: string | null
  imageUrl: string | null
  /** Texte (brut dans l'aperçu, HTML rendu par le serveur dans l'historique). */
  children: ReactNode
}

export const StaffEmbed = ({ title, color, mention, imageUrl, children }: StaffEmbedProps) => (
  <div className="grid gap-2">
    <p className="text-sm text-ink-muted">
      {mention ? (
        <span className="rounded bg-primary/15 px-1 font-medium text-primary">{mention}</span>
      ) : (
        'Personne n’est notifié.'
      )}
    </p>
    <div
      className="grid gap-2 rounded-lg border border-l-4 bg-muted/40 px-4 py-3"
      style={{ borderLeftColor: colorHex(color) }}
    >
      <p className="font-semibold break-words text-ink">{title || 'Titre de l’annonce'}</p>
      <div className="text-sm break-words text-ink">{children}</div>
      {imageUrl &&
        (previewableImage(imageUrl) ? (
          <img src={imageUrl} alt="" loading="lazy" className="max-h-64 w-full rounded-md object-cover" />
        ) : (
          <p className="flex items-center gap-1.5 text-xs break-all text-ink-subtle">
            <ImageIcon aria-hidden className="size-4 shrink-0" /> Image : {imageUrl}
          </p>
        ))}
    </div>
  </div>
)
