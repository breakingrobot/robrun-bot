// Galerie des cibles : cibles du cycle ou archives du wipe, filtre de statut, fiche ouverte par l'adresse
// (`?cible=…`, lien des fiches Discord).

import { getRouteApi, useNavigate } from '@tanstack/react-router'
import { Target } from 'lucide-react'

import type { CiblesBoard, CibleStatus } from '@/api/types'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/atoms/Select'
import { ToggleGroup, ToggleGroupItem } from '@/atoms/ToggleGroup'
import { filterCibles, STATUS_LABELS, STATUS_ORDER } from '@/lib/cibles'
import { ALL, compact, fromSelect } from '@/lib/search'
import type { SearchPatch } from '@/lib/search'
import { EmptyState } from '@/molecules/EmptyState'
import { CibleCard } from '@/pages/cibles/CibleCard'
import { CibleDialog } from '@/pages/cibles/CibleDialog'
import { CibleMissingDialog } from '@/pages/cibles/CibleMissingDialog'
import type { CiblesSearch } from '@/pages/cibles/cibles-search'

const route = getRouteApi('/serveurs/$guildId/cibles')

export type CiblesViewProps = {
  guildId: string
  board: CiblesBoard
  /** Membre du clan : voter, corriger ses fiches, convertir. */
  canAct: boolean
}

export const CiblesView = ({ guildId, board, canAct }: CiblesViewProps) => {
  const search = route.useSearch()
  const navigate = useNavigate({ from: '/serveurs/$guildId/cibles' })
  const go = (patch: SearchPatch<CiblesSearch>) =>
    void navigate({ search: (current) => compact({ ...current, ...patch }), replace: true })
  const etat = search.etat === 'archives' ? 'archives' : 'ouvertes'
  const shown = filterCibles(board.cibles, { etat, statut: search.statut })
  const selected = board.cibles.find((cible) => cible.id === search.cible)
  return (
    <>
      <div className="mb-4 flex flex-wrap items-center gap-3">
        <ToggleGroup
          type="single"
          value={etat}
          aria-label="Cibles affichées"
          onValueChange={(value) => {
            if (value) go({ etat: value === 'archives' ? 'archives' : undefined })
          }}
        >
          <ToggleGroupItem value="ouvertes">Cycle en cours</ToggleGroupItem>
          <ToggleGroupItem value="archives">Archives du wipe</ToggleGroupItem>
        </ToggleGroup>
        <Select
          value={search.statut ?? ALL}
          onValueChange={(value) => go({ statut: fromSelect(value) as CibleStatus | undefined })}
        >
          <SelectTrigger aria-label="Statut" className="w-full sm:w-44">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value={ALL}>Tous les statuts</SelectItem>
            {STATUS_ORDER.map((status) => (
              <SelectItem key={status} value={status}>
                {STATUS_LABELS[status]}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>
      {shown.length === 0 ? (
        <EmptyState title="Aucune cible ici" icon={<Target aria-hidden />}>
          {etat === 'archives'
            ? 'Les cibles d’un cycle terminé arrivent ici au wipe.'
            : 'Une base repérée ? Créez sa fiche avec /cible nouvelle sur Discord, captures à l’appui.'}
        </EmptyState>
      ) : (
        <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
          {shown.map((cible) => (
            <CibleCard
              key={cible.id}
              guildId={guildId}
              cible={cible}
              canAct={canAct}
              onOpen={(id) => go({ cible: id })}
            />
          ))}
        </div>
      )}
      {selected ? (
        <CibleDialog
          guildId={guildId}
          cible={selected}
          canAct={canAct}
          canCreateOp={board.canCreateOp}
          onClose={() => go({ cible: undefined })}
        />
      ) : (
        search.cible && <CibleMissingDialog onClose={() => go({ cible: undefined })} />
      )}
    </>
  )
}
