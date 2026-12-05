// Années de prison du cycle montré : déclarées par le membre (`stats.declarer`) jusqu'à 48 h après le wipe,
// corrigées pour n'importe quel membre du clan par le staff (`stats.gerer`), sans délai.

import { useState } from 'react'
import type { FormEvent } from 'react'

import { useDeclareJail } from '@/api/queries-stats'
import type { JailDeclare, MemberRef, StatsJail } from '@/api/types'
import { Button } from '@/atoms/Button'
import { Input } from '@/atoms/Input'
import { checkYears, JAIL_YEARS_MAX } from '@/lib/stats'
import { Field } from '@/molecules/Field'
import { MemberPicker } from '@/molecules/MemberPicker'

export type JailFormProps = {
  guildId: string
  jail: StatsJail
  /** Membre du clan avec `stats.declarer` : peut déclarer pour soi. */
  canDeclare: boolean
  canManage: boolean
  /** Membres du clan que le staff peut corriger. */
  clanMembers: MemberRef[]
}

const yearsLabel = (years: number) => `${years} an${years > 1 ? 's' : ''}`

export const JailForm = ({ guildId, jail, canDeclare, canManage, clanMembers }: JailFormProps) => {
  const mutation = useDeclareJail(guildId)
  const [target, setTarget] = useState<MemberRef | null>(null)
  const [draft, setDraft] = useState(jail.years === null ? '' : String(jail.years))
  const [error, setError] = useState<string | null>(null)

  if (!jail.open && !canManage) {
    return (
      <p className="text-sm text-ink-muted">
        {jail.years === null
          ? 'Rien de déclaré pour ce cycle. '
          : `${yearsLabel(jail.years)} déclaré${jail.years > 1 ? 's' : ''} pour ce cycle. `}
        La déclaration est close (48 h après le wipe) : un Lieutenant peut encore la corriger.
      </p>
    )
  }

  const choose = (member: MemberRef | null) => {
    setTarget(member)
    setDraft(member ? '' : jail.years === null ? '' : String(jail.years))
    setError(null)
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const checked = checkYears(draft)
    if ('error' in checked) {
      setError(checked.error)
      return
    }
    if (!target && !canDeclare) {
      setError('Choisissez le membre dont vous corrigez la déclaration.')
      return
    }
    setError(null)
    const body: JailDeclare = { cycleId: jail.cycleId, years: checked.years }
    if (target) body.userId = target.id
    mutation.mutate(body)
  }

  return (
    <form onSubmit={submit} className="grid gap-3 sm:max-w-md" noValidate>
      {canManage && (
        <Field label="Membre" hint="Staff : corriger la déclaration d’un membre du clan.">
          {(props) => (
            <MemberPicker
              id={props.id}
              members={clanMembers}
              value={target}
              onChange={choose}
              placeholder={canDeclare ? 'Vous-même' : 'Choisir un membre'}
            />
          )}
        </Field>
      )}
      <Field label="Années de prison" hint={`0 à ${JAIL_YEARS_MAX} ; 0 efface la déclaration.`} error={error}>
        {(props) => (
          <Input {...props} inputMode="numeric" value={draft} onChange={(event) => setDraft(event.target.value)} />
        )}
      </Field>
      <div>
        <Button type="submit" disabled={mutation.isPending}>
          Déclarer
        </Button>
      </div>
    </form>
  )
}
