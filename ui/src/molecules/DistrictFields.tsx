// Saisie d'un district nommé : liste des districts connus du serveur et saisie libre, niveau demandé seulement
// pour un district nouveau (celui d'un district connu est fixe).

import { useId } from 'react'

import type { DistrictView } from '@/api/types'
import { Input } from '@/atoms/Input'
import { ToggleGroup, ToggleGroupItem } from '@/atoms/ToggleGroup'
import { DISTRICT_NAME_MAX, findDistrict, readDistrict, tierLabel, TIERS } from '@/lib/districts'
import type { DistrictDraft } from '@/lib/districts'
import { Field } from '@/molecules/Field'

export type DistrictFieldsProps = {
  value: DistrictDraft
  onChange: (next: DistrictDraft) => void
  /** Référentiel du serveur. */
  known: readonly DistrictView[]
  /** Correction : vide garde le district actuel. */
  keepHint?: string | undefined
}

export const DistrictFields = ({ value, onChange, known, keepHint }: DistrictFieldsProps) => {
  const listId = useId()
  const typed = readDistrict(value.district)
  const found = typed.name === '' ? undefined : findDistrict(typed.name, known)
  const tierHint = found
    ? `Niveau connu : ${tierLabel(found.tier)}.`
    : typed.name === ''
      ? 'Seulement pour un district nouveau.'
      : 'District nouveau : précisez son niveau.'
  return (
    <>
      <Field label="District" hint={keepHint ?? 'Nom tel qu’affiché en jeu, par exemple Fall Rock.'}>
        {(props) => (
          <>
            <Input
              {...props}
              list={listId}
              autoComplete="off"
              maxLength={DISTRICT_NAME_MAX + 3}
              value={value.district}
              onChange={(event) => {
                const district = event.target.value
                // Le niveau d'un district connu est fixe : un niveau choisi avant est oublié.
                const match = findDistrict(readDistrict(district).name, known)
                onChange({ district, tier: match ? '' : value.tier })
              }}
            />
            <datalist id={listId}>
              {known.map((district) => (
                <option key={district.id} value={district.name}>
                  {district.label}
                </option>
              ))}
            </datalist>
          </>
        )}
      </Field>
      <Field label="Niveau" hint={tierHint}>
        {(props) => (
          <ToggleGroup
            {...props}
            type="single"
            aria-label="Niveau du district"
            disabled={found !== undefined}
            value={found ? String(found.tier) : value.tier}
            onValueChange={(tier) => onChange({ ...value, tier })}
          >
            {TIERS.map((tier) => (
              <ToggleGroupItem key={tier} value={String(tier)}>
                {tierLabel(tier)}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        )}
      </Field>
    </>
  )
}
