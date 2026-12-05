// Objectifs des jours 1 à 7 du cycle ; les Lieutenants et au-dessus les fixent.

import { Check, Pencil, X } from 'lucide-react'
import { useState } from 'react'
import type { FormEvent } from 'react'

import { useSetGoal } from '@/api/queries-clan'
import type { Goal } from '@/api/types'
import { Button } from '@/atoms/Button'
import { Card } from '@/atoms/Card'
import { Input } from '@/atoms/Input'
import { LIMITS } from '@/lib/clan'
import { useGuild } from '@/lib/guild-context'
import { Section } from '@/molecules/Section'

const DAYS = [1, 2, 3, 4, 5, 6, 7] as const

type GoalRowProps = { day: number; text: string | undefined; canEdit: boolean }

const GoalRow = ({ day, text, canEdit }: GoalRowProps) => {
  const { guild } = useGuild()
  const [editing, setEditing] = useState(false)
  const [value, setValue] = useState(text ?? '')
  const mutation = useSetGoal(guild.id)
  const submit = (event: FormEvent) => {
    event.preventDefault()
    mutation.mutate({ day, text: value.trim() }, { onSuccess: () => setEditing(false) })
  }
  return (
    <li className="flex min-h-12 items-center gap-3 px-4 py-2">
      <span className="w-12 shrink-0 text-sm font-medium text-ink-subtle">Jour {day}</span>
      {editing ? (
        <form className="flex min-w-0 flex-1 items-center gap-1" onSubmit={submit}>
          <Input
            aria-label={`Objectif du jour ${day}`}
            value={value}
            maxLength={LIMITS.goal}
            placeholder="Vide : pas d’objectif"
            onChange={(event) => setValue(event.target.value)}
            // oxlint-disable-next-line jsx-a11y/no-autofocus -- le champ vient d'être ouvert par l'utilisateur
            autoFocus
          />
          <Button type="submit" size="icon-sm" aria-label="Enregistrer" disabled={mutation.isPending}>
            <Check aria-hidden />
          </Button>
          <Button type="button" size="icon-sm" variant="ghost" aria-label="Annuler" onClick={() => setEditing(false)}>
            <X aria-hidden />
          </Button>
        </form>
      ) : (
        <>
          <span className={text ? 'min-w-0 flex-1 text-sm text-ink' : 'min-w-0 flex-1 text-sm text-ink-subtle'}>
            {text ?? 'Pas d’objectif'}
          </span>
          {canEdit && (
            <Button
              size="icon-sm"
              variant="ghost"
              aria-label={`Modifier l’objectif du jour ${day}`}
              onClick={() => {
                setValue(text ?? '')
                setEditing(true)
              }}
            >
              <Pencil aria-hidden />
            </Button>
          )}
        </>
      )}
    </li>
  )
}

export type GoalsSectionProps = { goals: Goal[]; canEdit: boolean }

export const GoalsSection = ({ goals, canEdit }: GoalsSectionProps) => (
  <Section title="Objectifs du cycle" description="Affichés chaque jour sur le panneau « Serveur du clan ».">
    <Card className="py-0">
      <ul className="divide-y">
        {DAYS.map((day) => (
          <GoalRow key={day} day={day} text={goals.find((goal) => goal.day === day)?.text} canEdit={canEdit} />
        ))}
      </ul>
    </Card>
  </Section>
)
