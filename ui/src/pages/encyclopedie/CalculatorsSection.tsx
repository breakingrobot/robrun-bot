// Calculateurs : années de prison (règle du cycle), décodeurs, blanchiment. Barème lu sur l'API.

import { useState } from 'react'
import type { ReactNode } from 'react'

import type { BaremeView } from '@/api/types'
import { Input } from '@/atoms/Input'
import {
  DEFENSE_MAX,
  decoderPlan,
  defenseTotal,
  heistDuration,
  jail,
  launderedIn,
  launderingMinutes,
} from '@/lib/encyclopedie'
import { formatMoney } from '@/lib/format'
import { Field } from '@/molecules/Field'
import { Section } from '@/molecules/Section'

const TIERS = ['I', 'II', 'III'] as const

/** Nombre saisi (espaces tolérés) ; vide ou illisible : `null`. */
const read = (text: string): number | null => {
  const value = Number(text.replaceAll(/\s/gu, ''))
  return text.trim() && Number.isFinite(value) && value >= 0 ? Math.floor(value) : null
}

/** Liste où la case `index` prend `value`. */
const setAt = (list: string[], set: (next: string[]) => void, index: number) => (value: string) =>
  set(list.map((item, i) => (i === index ? value : item)))

const Card = ({ title, children }: { title: string; children: ReactNode }) => (
  <div className="grid content-start gap-3 rounded-xl border bg-card px-4 py-3 shadow-xs">
    <h3 className="font-semibold text-ink">{title}</h3>
    {children}
  </div>
)

const JailCard = ({ bareme }: { bareme: BaremeView }) => {
  const [money, setMoney] = useState('')
  const amount = read(money)
  const result = amount === null ? null : jail(amount, bareme.jailYearCost, bareme.jailYearsMax)
  return (
    <Card title="Années de prison">
      <Field
        label="Argent au wipe ($)"
        hint={`1 an par ${formatMoney(bareme.jailYearCost)}, ${bareme.jailYearsMax} ans au plus.`}
      >
        {(props) => <Input {...props} inputMode="numeric" value={money} onChange={(e) => setMoney(e.target.value)} />}
      </Field>
      {result && (
        <p className="text-sm text-ink" role="status">
          <strong>{result.years} an(s)</strong>
          {result.nextYearIn === null
            ? ' : plafond atteint.'
            : `, encore ${formatMoney(result.nextYearIn)} pour l’année suivante.`}
        </p>
      )}
    </Card>
  )
}

const DecoderCard = ({ bareme }: { bareme: BaremeView }) => {
  const [base, setBase] = useState('')
  const [fuses, setFuses] = useState(['', '', ''])
  const [owned, setOwned] = useState(['', '', ''])
  const bare = read(base)
  const defense =
    bare === null
      ? null
      : defenseTotal(
          bare,
          fuses.map((f) => read(f) ?? 0),
          bareme.fuses,
        )
  // Palier laissé vide : sans limite.
  const available = owned.map((o) => read(o))
  const plan = defense === null ? undefined : decoderPlan(defense, available, bareme.decoders, bareme.decoderSeconds)
  return (
    <Card title="Décodeurs">
      <Field label="Défense nue du bâtiment">
        {(props) => <Input {...props} inputMode="numeric" value={base} onChange={(e) => setBase(e.target.value)} />}
      </Field>
      <div className="grid grid-cols-3 gap-2">
        {TIERS.map((tier, index) => (
          <Field key={tier} label={`Fusibles ${tier}`}>
            {(props) => (
              <Input
                {...props}
                inputMode="numeric"
                value={fuses[index]}
                onChange={(e) => setAt(fuses, setFuses, index)(e.target.value)}
              />
            )}
          </Field>
        ))}
        {TIERS.map((tier, index) => (
          <Field key={tier} label={`Décodeurs ${tier} en poche`}>
            {(props) => (
              <Input
                {...props}
                inputMode="numeric"
                placeholder="∞"
                value={owned[index]}
                onChange={(e) => setAt(owned, setOwned, index)(e.target.value)}
              />
            )}
          </Field>
        ))}
      </div>
      {plan === null && (
        <p className="text-sm text-danger">
          {defense !== null && defense > DEFENSE_MAX
            ? `Défense trop élevée pour le calcul (${DEFENSE_MAX} au plus).`
            : 'Vos décodeurs ne suffisent pas (ils ne s’achètent pas).'}
        </p>
      )}
      {plan && defense !== null && (
        <p className="text-sm text-ink" role="status">
          Défense {defense} :{' '}
          <strong>
            {plan.counts
              .map((count, i) => (count > 0 ? `${count} × ${TIERS[i]}` : null))
              .filter(Boolean)
              .join(', ') || 'rien à poser'}
          </strong>
          {plan.seconds > 0 ? ` · ${heistDuration(plan.seconds)} de pose` : ''}
        </p>
      )}
    </Card>
  )
}

const LaunderingCard = ({ bareme }: { bareme: BaremeView }) => {
  const [amount, setAmount] = useState('')
  const [hours, setHours] = useState('')
  const value = read(amount)
  const minutes = value === null ? null : launderingMinutes(value, bareme.launderingPerHour)
  const duration = read(hours)
  return (
    <Card title="Blanchiment">
      <p className="text-xs text-ink-subtle">
        Environ {formatMoney(bareme.launderingPerHour)} par heure au bureau nu, continue hors ligne.
      </p>
      <Field label="Montant à blanchir ($)">
        {(props) => <Input {...props} inputMode="numeric" value={amount} onChange={(e) => setAmount(e.target.value)} />}
      </Field>
      {minutes !== null && (
        <p className="text-sm text-ink">
          Environ <strong>{heistDuration(minutes * 60)}</strong>.
        </p>
      )}
      <Field label="Heures devant vous">
        {(props) => <Input {...props} inputMode="numeric" value={hours} onChange={(e) => setHours(e.target.value)} />}
      </Field>
      {duration !== null && (
        <p className="text-sm text-ink">
          Blanchi d’ici là : <strong>{formatMoney(launderedIn(duration * 60, bareme.launderingPerHour))}</strong>.
        </p>
      )}
    </Card>
  )
}

export const CalculatorsSection = ({ bareme, actions }: { bareme: BaremeView; actions?: ReactNode }) => (
  <Section
    id="calculateurs"
    title="Calculateurs"
    description="La rentabilité des braquages et le sac sont dans leurs sections."
    actions={actions}
  >
    <div className="grid gap-3 md:grid-cols-3">
      <JailCard bareme={bareme} />
      <DecoderCard bareme={bareme} />
      <LaunderingCard bareme={bareme} />
    </div>
  </Section>
)
