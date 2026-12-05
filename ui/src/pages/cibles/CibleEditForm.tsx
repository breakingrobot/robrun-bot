// Correction d'une fiche : nom, emplacement (district nommé et colonie), clan, notes (mêmes règles que le bot ;
// un champ vidé s'efface, sauf le district : vide, il reste).

import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useUpdateCible } from '@/api/queries-cibles'
import { districtsQuery } from '@/api/queries-raid'
import type { CibleView } from '@/api/types'
import { Button } from '@/atoms/Button'
import { Input } from '@/atoms/Input'
import { Textarea } from '@/atoms/Textarea'
import { checkCible, CLAN_MAX, NAME_MAX, NOTES_MAX } from '@/lib/cibles'
import type { CibleDraft } from '@/lib/cibles'
import { COLONIES } from '@/lib/raid'
import { CharCount } from '@/molecules/CharCount'
import { DistrictFields } from '@/molecules/DistrictFields'
import { Field } from '@/molecules/Field'

export type CibleEditFormProps = { guildId: string; cible: CibleView; onDone: () => void }

const draftOf = (cible: CibleView): CibleDraft => ({
  name: cible.name,
  district: cible.district?.name ?? '',
  tier: '',
  colony: String(cible.colony),
  clan: cible.clan ?? '',
  notes: cible.notes ?? '',
})

export const CibleEditForm = ({ guildId, cible, onDone }: CibleEditFormProps) => {
  const [draft, setDraft] = useState<CibleDraft>(() => draftOf(cible))
  const [error, setError] = useState<string | null>(null)
  const mutation = useUpdateCible(guildId)
  // `null` tant que la liste n'est pas chargée : le niveau n'est alors pas exigé ici, le serveur tranche.
  const known = useQuery(districtsQuery(guildId)).data?.districts ?? null

  const submit = (event: FormEvent) => {
    event.preventDefault()
    // District laissé tel quel : rien à renvoyer, la fiche garde le sien.
    const untouched = cible.district !== null && draft.district.trim() === cible.district.name && draft.tier === ''
    const checked = checkCible(untouched ? { ...draft, district: '' } : draft, known)
    if (!checked.ok) {
      setError(checked.error)
      return
    }
    setError(null)
    mutation.mutate({ cibleId: cible.id, body: checked.value }, { onSuccess: onDone })
  }

  const set = (key: keyof CibleDraft) => (event: { target: { value: string } }) =>
    setDraft((current) => ({ ...current, [key]: event.target.value }))

  return (
    <form className="grid gap-4" onSubmit={submit} noValidate aria-label="Modifier la fiche">
      <div className="grid gap-4 sm:grid-cols-2">
        <Field label="Nom">
          {(props) => <Input {...props} maxLength={NAME_MAX} value={draft.name} onChange={set('name')} />}
        </Field>
        <Field label="Clan (facultatif)">
          {(props) => <Input {...props} maxLength={CLAN_MAX} value={draft.clan} onChange={set('clan')} />}
        </Field>
      </div>
      <div className="grid gap-4 sm:grid-cols-2">
        <DistrictFields
          value={draft}
          known={known ?? []}
          onChange={(next) => setDraft((current) => ({ ...current, ...next }))}
          keepHint={cible.district ? undefined : `Actuellement : ${cible.label}. Vide : inchangé.`}
        />
        <Field label="Colonie" hint={`1 à ${COLONIES}`}>
          {(props) => <Input {...props} inputMode="numeric" value={draft.colony} onChange={set('colony')} />}
        </Field>
      </div>
      <Field label="Notes (facultatif)" hint={<CharCount value={draft.notes} max={NOTES_MAX} />}>
        {(props) => <Textarea {...props} rows={4} maxLength={NOTES_MAX} value={draft.notes} onChange={set('notes')} />}
      </Field>
      {error && (
        <p className="text-sm text-danger" role="alert">
          {error}
        </p>
      )}
      <div className="flex flex-wrap justify-end gap-2">
        <Button type="button" variant="ghost" onClick={onDone}>
          Annuler
        </Button>
        <Button type="submit" disabled={mutation.isPending}>
          Enregistrer
        </Button>
      </div>
    </form>
  )
}
