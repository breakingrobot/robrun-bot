import type { FicheView } from '@/api/types'
import { formatDay } from '@/lib/format'

/** Date de vérification, auteur de la dernière correction et provenance d'une fiche. */
export const FicheMeta = ({ fiche }: { fiche: Pick<FicheView, 'checkedOn' | 'updatedBy' | 'source'> }) => (
  <p className="text-xs text-ink-subtle">
    Vérifiée le {formatDay(fiche.checkedOn)}
    {fiche.updatedBy ? ` par ${fiche.updatedBy.name}` : ''}
    {fiche.source ? ` · ${fiche.source}` : ''}
  </p>
)
