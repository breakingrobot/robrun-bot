// Correction d'une fiche : nom, emplacement, clan, notes (mêmes bornes que le bot ; un champ vidé s'efface).

import { useState } from 'react'
import type { FormEvent } from 'react'

import { useUpdateCible } from '@/api/queries-cibles'
import type { CibleView } from '@/api/types'
import { Button } from '@/atoms/Button'
import { Input } from '@/atoms/Input'
import { Textarea } from '@/atoms/Textarea'
import { checkCible, CLAN_MAX, NAME_MAX, NOTES_MAX } from '@/lib/cibles'
import type { CibleDraft } from '@/lib/cibles'
import { COLONIES, DISTRICTS, PLOT_MAX } from '@/lib/raid'
import { CharCount } from '@/molecules/CharCount'
import { Field } from '@/molecules/Field'

export type CibleEditFormProps = { guildId: string; cible: CibleView; onDone: () => void }

const draftOf = (cible: CibleView): CibleDraft => ({
  name: cible.name,
  district: String(cible.district),
  colony: String(cible.colony),
  plot: cible.plot ?? '',
  clan: cible.clan ?? '',
  notes: cible.notes ?? '',
})

export const CibleEditForm = ({ guildId, cible, onDone }: CibleEditFormProps) => {
  const [draft, setDraft] = useState<CibleDraft>(() => draftOf(cible))
  const [error, setError] = useState<string | null>(null)
  const mutation = useUpdateCible(guildId)

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const checked = checkCible(draft)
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
      <div className="grid gap-4 sm:grid-cols-3">
        <Field label="District" hint={`1 à ${DISTRICTS}`}>
          {(props) => <Input {...props} inputMode="numeric" value={draft.district} onChange={set('district')} />}
        </Field>
        <Field label="Colonie" hint={`1 à ${COLONIES}`}>
          {(props) => <Input {...props} inputMode="numeric" value={draft.colony} onChange={set('colony')} />}
        </Field>
        <Field label="Terrain (facultatif)">
          {(props) => <Input {...props} maxLength={PLOT_MAX} value={draft.plot} onChange={set('plot')} />}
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
