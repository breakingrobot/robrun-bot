// Conversion en op de raid : jour et heure de Paris ; l'op naît sur le serveur de jeu de la cible.

import { CalendarPlus } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useConvertCible } from '@/api/queries-cibles'
import { Button } from '@/atoms/Button'
import { Input } from '@/atoms/Input'
import { todayParis } from '@/lib/format'
import { Field } from '@/molecules/Field'

export type CibleOpFormProps = { guildId: string; cibleId: string }

export const CibleOpForm = ({ guildId, cibleId }: CibleOpFormProps) => {
  const [date, setDate] = useState(todayParis)
  const [time, setTime] = useState('')
  const [error, setError] = useState<string | null>(null)
  const mutation = useConvertCible(guildId)

  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (!/^\d{1,2}:\d{2}$/u.test(time)) {
      setError('Heure de Paris, par exemple 21:00.')
      return
    }
    setError(null)
    mutation.mutate({ cibleId, body: { date: date || null, time } })
  }

  return (
    <form
      className="grid gap-3 rounded-lg border p-4 sm:grid-cols-[1fr_1fr_auto] sm:items-end"
      onSubmit={submit}
      noValidate
      aria-label="Planifier une op de raid"
    >
      <Field label="Jour de l’op" hint="Heure de Paris.">
        {(props) => <Input {...props} type="date" value={date} onChange={(event) => setDate(event.target.value)} />}
      </Field>
      <Field label="Heure" error={error}>
        {(props) => <Input {...props} type="time" value={time} onChange={(event) => setTime(event.target.value)} />}
      </Field>
      <Button type="submit" disabled={mutation.isPending}>
        <CalendarPlus aria-hidden /> Créer l’op de raid
      </Button>
    </form>
  )
}
