// Trocs de Lenny, clés et cartes : même liste de fiches, champs propres à chaque sorte.

import { ExternalLink } from 'lucide-react'

import type { FicheKind, FicheView } from '@/api/types'
import { heistsUsing } from '@/lib/encyclopedie'
import { EmptyState } from '@/molecules/EmptyState'
import { Section } from '@/molecules/Section'
import { FicheDialog } from '@/pages/encyclopedie/FicheDialog'
import { FicheMeta } from '@/pages/encyclopedie/FicheMeta'

export type FichesSectionProps = {
  guildId: string
  kind: Extract<FicheKind, 'troc' | 'cle' | 'carte'>
  fiches: FicheView[]
  canEdit: boolean
}

const TEXTS = {
  troc: {
    id: 'trocs',
    title: 'Trocs de Lenny',
    description: 'Ce que Lenny donne, et ce qu’il demande en échange.',
    empty: 'Aucun troc relevé pour l’instant.',
  },
  cle: {
    id: 'cles',
    title: 'Clés',
    description: 'Clés et cartes d’accès, avec les braquages qui les demandent.',
    empty: 'Aucune clé relevée pour l’instant.',
  },
  carte: {
    id: 'cartes',
    title: 'Cartes',
    description: 'Liens vers les cartes de Looty Bay (sites externes).',
    empty: 'Aucune carte : un lieutenant ajoute les liens utiles.',
  },
} as const

export const FichesSection = ({ guildId, kind, fiches, canEdit }: FichesSectionProps) => {
  const texts = TEXTS[kind]
  const list = fiches.filter((fiche) => fiche.kind === kind)
  return (
    <Section
      id={texts.id}
      title={texts.title}
      description={texts.description}
      actions={canEdit ? <FicheDialog guildId={guildId} kind={kind} /> : undefined}
    >
      {list.length === 0 ? (
        <EmptyState title={texts.empty}>Les fiches se corrigent ici, et se lisent aussi sur Discord.</EmptyState>
      ) : (
        <ul className="grid gap-2 sm:grid-cols-2">
          {list.map((fiche) => {
            const heists = kind === 'cle' ? heistsUsing(fiches, fiche.name) : []
            return (
              <li key={fiche.id} className="grid gap-1 rounded-xl border bg-card px-4 py-3 shadow-xs">
                {kind === 'carte' && fiche.url ? (
                  <a
                    href={fiche.url}
                    target="_blank"
                    rel="noreferrer noopener"
                    className="tap inline-flex items-center gap-1 font-semibold text-brand hover:underline"
                  >
                    {fiche.name} <ExternalLink aria-hidden className="size-3.5" />
                  </a>
                ) : (
                  <span className="font-semibold text-ink">{fiche.name}</span>
                )}
                {kind === 'troc' && (
                  <p className="text-sm text-ink-muted">Lenny demande : {fiche.gives ?? 'inconnu'}</p>
                )}
                {heists.length > 0 && <p className="text-sm text-ink-muted">Sert pour : {heists.join(', ')}</p>}
                {fiche.notes && <p className="text-sm text-ink-muted">{fiche.notes}</p>}
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <FicheMeta fiche={fiche} />
                  {canEdit && <FicheDialog guildId={guildId} kind={kind} fiche={fiche} />}
                </div>
              </li>
            )
          })}
        </ul>
      )}
    </Section>
  )
}
