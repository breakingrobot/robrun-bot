// Lancer un minuteur : un bouton par type avec la durée calculée pour la personne (améliorations, réglages du
// serveur) ; nom et durée à la main facultatifs.

import { useState } from 'react'
import type { FormEvent } from 'react'

import { useStartTimer } from '@/api/queries-minuteurs'
import type { TimerKind, TimerKindChoice } from '@/api/types'
import { Button } from '@/atoms/Button'
import { Input } from '@/atoms/Input'
import { checkTimerDraft, CUSTOM_MINUTES_MAX, durationLabel, KIND_EMOJI, NAME_MAX } from '@/lib/minuteurs'
import type { TimerDraft } from '@/lib/minuteurs'
import { EmptyState } from '@/molecules/EmptyState'
import { Field } from '@/molecules/Field'
import { Section } from '@/molecules/Section'

export type StartTimerSectionProps = {
  guildId: string
  kinds: TimerKindChoice[]
  /** Membre du clan : rien n'est lancé au nom de quelqu'un d'extérieur. */
  canAct: boolean
}

export const StartTimerSection = ({ guildId, kinds, canAct }: StartTimerSectionProps) => {
  const [draft, setDraft] = useState<TimerDraft>({ name: '', minutes: '' })
  const [error, setError] = useState<string | null>(null)
  const mutation = useStartTimer(guildId)

  const start = (kind: TimerKind) => {
    const checked = checkTimerDraft(kind, draft)
    if (!checked.ok) {
      setError(checked.error)
      return
    }
    setError(null)
    mutation.mutate(checked.value, { onSuccess: () => setDraft({ name: '', minutes: '' }) })
  }

  const set = (key: keyof TimerDraft) => (event: { target: { value: string } }) =>
    setDraft((current) => ({ ...current, [key]: event.target.value }))

  return (
    <Section
      id="lancer"
      title="Lancer un minuteur"
      description="Un clic suffit : le bot vous envoie un message privé avec « Relancer » quand c’est prêt."
    >
      {canAct ? (
        <form className="grid gap-4" noValidate onSubmit={(event: FormEvent) => event.preventDefault()}>
          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Nom" hint="Facultatif : par défaut, le type du minuteur">
              {(props) => <Input {...props} maxLength={NAME_MAX} value={draft.name} onChange={set('name')} />}
            </Field>
            <Field label="Durée à la main" hint={`Facultatif, en minutes (1 à ${CUSTOM_MINUTES_MAX})`} error={error}>
              {(props) => <Input {...props} inputMode="numeric" value={draft.minutes} onChange={set('minutes')} />}
            </Field>
          </div>
          <div className="grid gap-2 sm:grid-cols-3">
            {kinds.map((choice) => (
              <Button
                key={choice.kind}
                type="button"
                variant="outline"
                className="h-auto justify-start py-3"
                disabled={mutation.isPending}
                onClick={() => start(choice.kind)}
              >
                <span aria-hidden>{KIND_EMOJI[choice.kind]}</span>
                <span className="font-semibold text-ink">{choice.label}</span>
                <span className="ml-auto text-ink-muted tabular-nums">
                  {draft.minutes.trim() === '' ? durationLabel(choice.seconds) : 'à la main'}
                </span>
              </Button>
            ))}
          </div>
        </form>
      ) : (
        <EmptyState title="Réservé aux membres du clan">
          Les minuteurs se lancent au nom d’un membre du clan : demandez le rôle membre.
        </EmptyState>
      )}
    </Section>
  )
}
