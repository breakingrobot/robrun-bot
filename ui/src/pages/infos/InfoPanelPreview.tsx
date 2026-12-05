// Aperçu d'un panneau d'information, à la manière d'un embed Discord (texte brut, jamais de HTML).

import { Badge } from '@/atoms/Badge'
import type { Shown } from '@/lib/infos'

export type InfoPanelPreviewProps = { shown: Shown; imageUrl: string }

export const InfoPanelPreview = ({ shown, imageUrl }: InfoPanelPreviewProps) => (
  <figure className="bg-surface-raised grid gap-2 rounded-md border border-l-4 border-l-brand p-4 text-sm">
    <figcaption className="font-semibold break-words text-ink">{shown.title}</figcaption>
    <p className="break-words whitespace-pre-wrap text-ink-muted">{shown.body}</p>
    {imageUrl.trim() && <p className="truncate text-xs text-ink-subtle">Image : {imageUrl.trim()}</p>}
    {shown.footer && <p className="text-xs break-words text-ink-subtle">{shown.footer}</p>}
    {shown.button && (
      <div>
        <Badge variant="neutral">{shown.button}</Badge>
      </div>
    )}
  </figure>
)
