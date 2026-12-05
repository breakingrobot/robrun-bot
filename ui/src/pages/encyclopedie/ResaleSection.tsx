// Revente : objets avec leur prix de base, et calculateur de sac selon la notoriété (objets volés ou cargo).

import { useState } from 'react'

import type { BaremeView, FicheView } from '@/api/types'
import { Input } from '@/atoms/Input'
import { ToggleGroup, ToggleGroupItem } from '@/atoms/ToggleGroup'
import { bagTotal, heistsUsing, levelPercent } from '@/lib/encyclopedie'
import { formatMoney, plural } from '@/lib/format'
import { EmptyState } from '@/molecules/EmptyState'
import { Section } from '@/molecules/Section'
import { FicheDialog } from '@/pages/encyclopedie/FicheDialog'
import { FicheMeta } from '@/pages/encyclopedie/FicheMeta'

export type ResaleSectionProps = {
  guildId: string
  fiches: FicheView[]
  bareme: BaremeView
  canEdit: boolean
}

const LEVELS = [1, 2, 3, 4, 5]

export const ResaleSection = ({ guildId, fiches, bareme, canEdit }: ResaleSectionProps) => {
  const items = fiches.filter((fiche) => fiche.kind === 'objet')
  const [level, setLevel] = useState(1)
  const [cargo, setCargo] = useState(false)
  const [quantities, setQuantities] = useState<Record<string, string>>({})
  const percent = levelPercent(cargo ? bareme.cargoPercent : bareme.stolenPercent, level)
  const lines = items.flatMap((item) => {
    const quantity = Number(quantities[item.id] ?? '')
    return Number.isInteger(quantity) && quantity > 0 ? [{ price: item.price, quantity }] : []
  })
  const bag = bagTotal(lines, percent)
  return (
    <Section
      id="revente"
      title="Revente"
      description="Prix de base (notoriété 1). Indiquez les quantités : le sac s’additionne au multiplicateur choisi."
      actions={canEdit ? <FicheDialog guildId={guildId} kind="objet" /> : undefined}
    >
      {items.length === 0 ? (
        <EmptyState title="Aucun objet">Un lieutenant ajoute les objets et leur prix de revente.</EmptyState>
      ) : (
        <div className="grid gap-4">
          <div className="grid gap-3 rounded-xl border bg-card px-4 py-3 shadow-xs">
            <div className="flex flex-wrap items-center gap-2">
              <ToggleGroup
                type="single"
                aria-label="Niveau de notoriété"
                value={String(level)}
                onValueChange={(value) => value && setLevel(Number(value))}
              >
                {LEVELS.map((value) => (
                  <ToggleGroupItem key={value} value={String(value)} aria-label={`Niveau ${value}`}>
                    N{value}
                  </ToggleGroupItem>
                ))}
              </ToggleGroup>
              <ToggleGroup
                type="single"
                aria-label="Sorte de butin"
                value={cargo ? 'cargo' : 'vol'}
                onValueChange={(value) => value && setCargo(value === 'cargo')}
              >
                <ToggleGroupItem value="vol">Objets volés</ToggleGroupItem>
                <ToggleGroupItem value="cargo">Cargo</ToggleGroupItem>
              </ToggleGroup>
            </div>
            <p className="text-sm text-ink-muted">
              Multiplicateur ×{(percent / 100).toLocaleString('fr-FR')} · départ : niveau 1 en trio, 2 en duo, 4 en
              solo.
            </p>
            {lines.length === 0 ? (
              <p className="text-sm text-ink-subtle">Sac vide : indiquez des quantités.</p>
            ) : (
              <p className="text-lg font-semibold text-ink">
                Sac : <span data-testid="bag-total">{formatMoney(bag.total)}</span>
                {bag.unknown > 0 && (
                  <span className="ml-2 text-sm font-normal text-internal">
                    ({bag.unknown} {plural(bag.unknown, 'objet')} sans prix connu, non compté)
                  </span>
                )}
              </p>
            )}
          </div>
          <ul className="grid gap-2 sm:grid-cols-2">
            {items.map((item) => (
              <li key={item.id} className="grid gap-1 rounded-xl border bg-card px-4 py-3 shadow-xs">
                <div className="flex items-center justify-between gap-3">
                  <span className="font-semibold text-ink">{item.name}</span>
                  <Input
                    aria-label={`Quantité de ${item.name}`}
                    inputMode="numeric"
                    className="w-20"
                    value={quantities[item.id] ?? ''}
                    placeholder="0"
                    onChange={(event) => setQuantities((current) => ({ ...current, [item.id]: event.target.value }))}
                  />
                </div>
                <p className="text-sm text-ink-muted">
                  {item.price === null ? 'Prix inconnu' : `${formatMoney(item.price)} pièce`}
                  {item.notes ? ` · ${item.notes}` : ''}
                </p>
                {heistsUsing(fiches, item.name).length > 0 && (
                  <p className="text-sm text-ink-muted">Sert pour : {heistsUsing(fiches, item.name).join(', ')}</p>
                )}
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <FicheMeta fiche={item} />
                  {canEdit && <FicheDialog guildId={guildId} kind="objet" fiche={item} />}
                </div>
              </li>
            ))}
          </ul>
        </div>
      )}
    </Section>
  )
}
