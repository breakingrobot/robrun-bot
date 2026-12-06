// Districts du serveur : nom et niveau tels qu'affichés en jeu, alimentés par les déclarations de bases et de
// cibles. Le staff (`raid.districts`) corrige, fusionne un doublon, retire un district qui ne sert plus.

import { useQuery } from '@tanstack/react-query'
import { Map as MapIcon, Trash2 } from 'lucide-react'

import { districtsQuery, useRemoveDistrict } from '@/api/queries-raid'
import type { DistrictEntry } from '@/api/types'
import { Button } from '@/atoms/Button'
import { ConfirmAction } from '@/molecules/ConfirmAction'
import { EmptyState } from '@/molecules/EmptyState'
import { QueryError } from '@/molecules/QueryError'
import { Section } from '@/molecules/Section'
import { DistrictDialog } from '@/pages/raid/DistrictDialog'

export type DistrictsSectionProps = { guildId: string }

const plural = (count: number, word: string) => `${count} ${word}${count > 1 ? 's' : ''}`

/** « 2 bases · 1 cible · ajouté par Elodie » (cibles sans `cible.voir`, auteur pour le staff : masqués). */
const uses = ({ bases, cibles, createdBy }: DistrictEntry) =>
  [
    plural(bases, 'base'),
    cibles === null ? null : plural(cibles, 'cible'),
    createdBy ? `ajouté par ${createdBy.name}` : null,
  ]
    .filter(Boolean)
    .join(' · ')

export const DistrictsSection = ({ guildId }: DistrictsSectionProps) => {
  const query = useQuery(districtsQuery(guildId))
  const remove = useRemoveDistrict(guildId)
  if (query.isPending) return null
  return (
    <Section
      id="districts"
      title="Districts"
      description="Ajoutés au fil des déclarations, avec leur niveau (T1 à T3). Le niveau d’un district connu ne se redemande pas."
    >
      {query.isError ? (
        <QueryError error={query.error} retry={() => void query.refetch()} />
      ) : (
        <DistrictList guildId={guildId} list={query.data} remove={remove} />
      )}
    </Section>
  )
}

type DistrictListProps = {
  guildId: string
  list: { districts: DistrictEntry[]; canManage: boolean }
  remove: ReturnType<typeof useRemoveDistrict>
}

const DistrictList = ({ guildId, list: { districts, canManage }, remove }: DistrictListProps) =>
  districts.length === 0 ? (
    <EmptyState title="Aucun district connu" icon={<MapIcon aria-hidden />}>
      Le premier district s’ajoute avec la première base ou la première cible déclarée.
    </EmptyState>
  ) : (
    <ul className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
      {districts.map((district) => (
        <li
          key={district.id}
          className="flex flex-wrap items-center justify-between gap-2 rounded-xl border bg-card px-4 py-3"
        >
          <div className="grid gap-0.5">
            <span className="font-semibold text-ink">{district.label}</span>
            <span className="text-xs text-ink-subtle">{uses(district)}</span>
          </div>
          {canManage && (
            <div className="flex flex-wrap gap-1">
              <DistrictDialog guildId={guildId} district={district} known={districts} />
              {district.bases + (district.cibles ?? 0) === 0 && (
                <ConfirmAction
                  trigger={
                    <Button size="sm" variant="ghost" aria-label={`Retirer ${district.label}`}>
                      <Trash2 aria-hidden /> Retirer
                    </Button>
                  }
                  title={`Retirer ${district.label} ?`}
                  description="Aucune base ni cible ne s’en sert : il disparaît de la liste proposée."
                  confirm="Oui, retirer"
                  pending={remove.isPending}
                  onConfirm={() => remove.mutate(district.id)}
                />
              )}
            </div>
          )}
        </li>
      ))}
    </ul>
  )
